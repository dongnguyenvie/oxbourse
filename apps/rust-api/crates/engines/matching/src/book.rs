//! The order book: price levels in a `BTreeMap`, FIFO queues in a slot arena, O(1) cancel
//! (SPT-1).

use std::collections::{BTreeMap, HashMap};

use crate::types::{BookError, Lots, OrderId, RestingOrder, Side, Ticks};

/// One arena slot: an order and its neighbours in the queue of its level.
#[derive(Debug)]
struct Node {
    order: RestingOrder,
    prev: Option<usize>,
    next: Option<usize>,
}

/// FIFO queue of one price: head is the oldest order (first to fill).
#[derive(Debug, Clone, Copy)]
struct Level {
    head: usize,
    tail: usize,
    total: Lots,
    count: usize,
}

/// Aggregate of one price level, as depth reads it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LevelView {
    /// The price of the level.
    pub price: Ticks,
    /// Total remaining size at the level.
    pub total: Lots,
    /// Number of resting orders at the level.
    pub count: usize,
}

/// The order book of one symbol. Not `Sync` by intent of use: one owner thread (EXC-23).
#[derive(Debug, Default)]
pub struct OrderBook {
    bids: BTreeMap<Ticks, Level>,
    asks: BTreeMap<Ticks, Level>,
    slots: Vec<Option<Node>>,
    free: Vec<usize>,
    index: HashMap<OrderId, usize>,
}

impl OrderBook {
    /// An empty book.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Number of resting orders.
    #[must_use]
    pub fn len(&self) -> usize {
        self.index.len()
    }

    /// True when no order rests.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.index.is_empty()
    }

    /// The resting order with this id.
    #[must_use]
    pub fn get(&self, id: OrderId) -> Option<&RestingOrder> {
        self.index
            .get(&id)
            .and_then(|&slot| self.node(slot))
            .map(|n| &n.order)
    }

    /// Best level of a side: highest bid, lowest ask.
    #[must_use]
    pub fn best(&self, side: Side) -> Option<LevelView> {
        let entry = match side {
            Side::Buy => self.bids.iter().next_back(),
            Side::Sell => self.asks.iter().next(),
        };
        entry.map(|(&price, level)| view(price, level))
    }

    /// The order first in line on a side: best price, then earliest accepted (SPT-4).
    #[must_use]
    pub fn front(&self, side: Side) -> Option<&RestingOrder> {
        let level = match side {
            Side::Buy => self.bids.values().next_back(),
            Side::Sell => self.asks.values().next(),
        }?;
        self.node(level.head).map(|n| &n.order)
    }

    /// Up to `limit` levels of a side, best first.
    #[must_use]
    pub fn depth(&self, side: Side, limit: usize) -> Vec<LevelView> {
        let to_view = |(&price, level): (&Ticks, &Level)| view(price, level);
        match side {
            Side::Buy => self.bids.iter().rev().take(limit).map(to_view).collect(),
            Side::Sell => self.asks.iter().take(limit).map(to_view).collect(),
        }
    }

    /// Orders of one level in queue order (oldest first).
    pub fn level_orders(&self, side: Side, price: Ticks) -> impl Iterator<Item = &RestingOrder> {
        let mut cursor = self.levels(side).get(&price).map(|l| l.head);
        std::iter::from_fn(move || {
            let node = self.node(cursor?)?;
            cursor = node.next;
            Some(&node.order)
        })
    }

    /// Rests an order at the tail of its price level. O(log levels) for the level lookup, O(1) for
    /// the queue. The caller (matching, OXB-7.2) has already taken what crosses.
    pub fn insert(&mut self, order: RestingOrder) -> Result<(), BookError> {
        if order.remaining == Lots(0) {
            return Err(BookError::ZeroSize);
        }
        if self.index.contains_key(&order.id) {
            return Err(BookError::DuplicateOrder(order.id));
        }
        let slot = self.alloc(Node {
            order,
            prev: None,
            next: None,
        });
        let levels = self.levels_mut(order.side);
        let old_tail = if let Some(level) = levels.get_mut(&order.price) {
            let old = level.tail;
            level.tail = slot;
            level.total = Lots(level.total.0.saturating_add(order.remaining.0));
            level.count += 1;
            Some(old)
        } else {
            {
                levels.insert(
                    order.price,
                    Level {
                        head: slot,
                        tail: slot,
                        total: order.remaining,
                        count: 1,
                    },
                );
                None
            }
        };
        if let Some(old) = old_tail {
            if let Some(n) = self.node_mut(old) {
                n.next = Some(slot);
            }
            if let Some(n) = self.node_mut(slot) {
                n.prev = Some(old);
            }
        }
        self.index.insert(order.id, slot);
        Ok(())
    }

    /// Removes an order by id and returns it. O(1) unlink; O(log levels) only when its level
    /// empties. Unknown id → [`BookError::NotFound`] (the gateway maps it to `ORDER_NOT_OPEN`,
    /// SPT-8).
    pub fn cancel(&mut self, id: OrderId) -> Result<RestingOrder, BookError> {
        let slot = *self.index.get(&id).ok_or(BookError::NotFound(id))?;
        let order = self.unlink(slot).ok_or(BookError::NotFound(id))?;
        self.index.remove(&id);
        Ok(order)
    }

    /// Takes `by` lots off a resting order (a fill) keeping its place in the queue; when nothing
    /// is left the order leaves the book. Returns the order as it is after the reduce.
    pub fn reduce(&mut self, id: OrderId, by: Lots) -> Result<RestingOrder, BookError> {
        let slot = *self.index.get(&id).ok_or(BookError::NotFound(id))?;
        let order = self.node(slot).ok_or(BookError::NotFound(id))?.order;
        if by.0 > order.remaining.0 {
            return Err(BookError::ReduceTooLarge {
                by,
                remaining: order.remaining,
            });
        }
        if by == order.remaining {
            self.cancel(id)?;
            return Ok(RestingOrder {
                remaining: Lots(0),
                ..order
            });
        }
        if let Some(level) = self.levels_mut(order.side).get_mut(&order.price) {
            level.total = Lots(level.total.0 - by.0);
        }
        let node = self.node_mut(slot).ok_or(BookError::NotFound(id))?;
        node.order.remaining = Lots(node.order.remaining.0 - by.0);
        Ok(node.order)
    }

    /// Resting orders of one side in matching order: best price first, each level oldest first
    /// (SPT-4). Used by the FOK fillability check (OXB-7.2).
    pub fn side_orders(&self, side: Side) -> Box<dyn Iterator<Item = &RestingOrder> + '_> {
        match side {
            Side::Buy => Box::new(
                self.bids
                    .keys()
                    .rev()
                    .flat_map(move |&p| self.level_orders(Side::Buy, p)),
            ),
            Side::Sell => Box::new(
                self.asks
                    .keys()
                    .flat_map(move |&p| self.level_orders(Side::Sell, p)),
            ),
        }
    }

    /// Every resting order, bids best first then asks best first, each level in queue order;
    /// the order a snapshot writes them (EXC-24).
    pub fn orders(&self) -> impl Iterator<Item = &RestingOrder> {
        let bids = self
            .bids
            .keys()
            .rev()
            .flat_map(|&p| self.level_orders(Side::Buy, p));
        let asks = self
            .asks
            .keys()
            .flat_map(|&p| self.level_orders(Side::Sell, p));
        bids.chain(asks)
    }

    fn levels(&self, side: Side) -> &BTreeMap<Ticks, Level> {
        match side {
            Side::Buy => &self.bids,
            Side::Sell => &self.asks,
        }
    }

    fn levels_mut(&mut self, side: Side) -> &mut BTreeMap<Ticks, Level> {
        match side {
            Side::Buy => &mut self.bids,
            Side::Sell => &mut self.asks,
        }
    }

    fn node(&self, slot: usize) -> Option<&Node> {
        self.slots.get(slot).and_then(Option::as_ref)
    }

    fn node_mut(&mut self, slot: usize) -> Option<&mut Node> {
        self.slots.get_mut(slot).and_then(Option::as_mut)
    }

    fn alloc(&mut self, node: Node) -> usize {
        if let Some(slot) = self.free.pop() {
            self.slots[slot] = Some(node);
            slot
        } else {
            self.slots.push(Some(node));
            self.slots.len() - 1
        }
    }

    /// Frees a slot and fixes its neighbours and level; the caller removes the index entry.
    fn unlink(&mut self, slot: usize) -> Option<RestingOrder> {
        let Node { order, prev, next } = self.slots.get_mut(slot)?.take()?;
        self.free.push(slot);
        if let Some(p) = prev.and_then(|p| self.node_mut(p)) {
            p.next = next;
        }
        if let Some(n) = next.and_then(|n| self.node_mut(n)) {
            n.prev = prev;
        }
        let levels = self.levels_mut(order.side);
        let emptied = match levels.get_mut(&order.price) {
            Some(level) => {
                level.count -= 1;
                level.total = Lots(level.total.0.saturating_sub(order.remaining.0));
                if level.head == slot {
                    level.head = next.unwrap_or(level.head);
                }
                if level.tail == slot {
                    level.tail = prev.unwrap_or(level.tail);
                }
                level.count == 0
            }
            None => false,
        };
        if emptied {
            levels.remove(&order.price);
        }
        Some(order)
    }
}

fn view(price: Ticks, level: &Level) -> LevelView {
    LevelView {
        price,
        total: level.total,
        count: level.count,
    }
}
