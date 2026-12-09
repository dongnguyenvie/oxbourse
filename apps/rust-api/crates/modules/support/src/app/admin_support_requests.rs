use oxb_kernel_core::{AppError, PageInfo, PageInput, paging};
use serde::{Deserialize, Serialize};

use super::{Row, UseCases};
use crate::domain::{GROUP_REST, GROUP_SAFETY, ListFilter, Request};

/// What `adminSupportRequests` takes.
#[derive(Debug, Clone, Default)]
pub struct RequestsPageInput {
    pub filter: ListFilter,
    pub page: PageInput,
}

/// A page of the admin queue.
#[derive(Debug, Clone)]
pub struct RequestsPage {
    pub rows: Vec<Row>,
    pub page_info: PageInfo,
    pub total_count: i64,
}

/// The cursor is the group and the id (UUID v7 ids are time-ordered).
#[derive(Debug, Serialize, Deserialize)]
struct Cursor {
    g: i32,
    id: String,
}

impl UseCases {
    /// The admin queue: SAFETY first, then oldest first, so the longest-waiting request of each
    /// group is on top (APP-20).
    pub async fn admin_support_requests(
        &self,
        input: RequestsPageInput,
    ) -> Result<RequestsPage, AppError> {
        let size = i64::try_from(input.page.fetch_limit()).unwrap_or(i64::MAX);
        let after: Option<Cursor> = match input.page.after() {
            Some(c) => {
                let c: Cursor = paging::decode(c)?;
                if c.g != GROUP_SAFETY && c.g != GROUP_REST {
                    return Err(AppError::bad_request(
                        oxb_kernel_core::codes::INVALID_CURSOR,
                        "",
                    ));
                }
                Some(c)
            }
            None => None,
        };
        let conn = || self.db.conn();
        let mut rows: Vec<(i32, Request)> = Vec::new();
        if after.as_ref().is_none_or(|a| a.g == GROUP_SAFETY) {
            let after_id = after.as_ref().map(|a| a.id.as_str());
            for r in self
                .repo
                .list_group(conn(), input.filter, GROUP_SAFETY, after_id, size)
                .await?
            {
                rows.push((GROUP_SAFETY, r));
            }
        }
        let have = i64::try_from(rows.len()).unwrap_or(i64::MAX);
        if have < size {
            let after_id = after
                .as_ref()
                .filter(|a| a.g == GROUP_REST)
                .map(|a| a.id.as_str());
            for r in self
                .repo
                .list_group(conn(), input.filter, GROUP_REST, after_id, size - have)
                .await?
            {
                rows.push((GROUP_REST, r));
            }
        }
        let total_count = self.repo.count(conn(), input.filter).await?;
        let page = paging::build(rows, &input.page, |(g, r)| Cursor {
            g: *g,
            id: r.id.clone(),
        })?;
        let reqs = page.data.into_iter().map(|(_, r)| r).collect();
        Ok(RequestsPage {
            rows: self.rows_of(reqs).await,
            page_info: page.page_info,
            total_count,
        })
    }
}

#[cfg(test)]
mod tests {
    use oxb_kernel_core::PageInput;
    use oxb_kernel_core::enums::{SupportCategory, SupportRequestStatus};

    use super::RequestsPageInput;
    use crate::app::testing::Harness;
    use crate::domain::ListFilter;

    fn page(first: i64, after: Option<String>) -> RequestsPageInput {
        RequestsPageInput {
            filter: ListFilter::default(),
            page: PageInput { first, after },
        }
    }

    #[tokio::test]
    async fn admin_support_requests_rules() {
        let h = Harness::new();
        let c = &h.cases;
        // creation order: bug1, SAFETY1, bug2, SAFETY2, bug3 (ids are time-ordered)
        let mut made = Vec::new();
        for cat in [
            SupportCategory::Bug,
            SupportCategory::Safety,
            SupportCategory::Bug,
            SupportCategory::Safety,
            SupportCategory::Bug,
        ] {
            made.push(h.request(None, Some("a@b.dev"), cat));
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
        let ids = |p: &super::RequestsPage| -> Vec<String> {
            p.rows.iter().map(|r| r.request.id.clone()).collect()
        };
        let want = [1, 3, 0, 2, 4].map(|i| made[i].id.clone());

        // SAFETY first then the rest, oldest first within each group
        let all = c.admin_support_requests(page(10, None)).await.unwrap();
        assert_eq!(ids(&all), want);
        assert_eq!(all.total_count, 5);
        assert!(!all.page_info.has_next_page);

        // a cursor spans the groups: pages of 2 give the same sequence
        let p1 = c.admin_support_requests(page(2, None)).await.unwrap();
        assert!(p1.page_info.has_next_page);
        let p2 = c
            .admin_support_requests(page(2, p1.page_info.end_cursor.clone()))
            .await
            .unwrap();
        assert!(p2.page_info.has_next_page);
        let p3 = c
            .admin_support_requests(page(2, p2.page_info.end_cursor.clone()))
            .await
            .unwrap();
        assert!(!p3.page_info.has_next_page);
        let mut got = ids(&p1);
        got.extend(ids(&p2));
        got.extend(ids(&p3));
        assert_eq!(got, want);

        // filters narrow the list and the total
        let f = RequestsPageInput {
            filter: ListFilter {
                status: Some(SupportRequestStatus::Open),
                category: Some(SupportCategory::Safety),
            },
            page: PageInput::default(),
        };
        let only = c.admin_support_requests(f).await.unwrap();
        assert_eq!((only.rows.len(), only.total_count), (2, 2));

        // a bad cursor is INVALID_CURSOR
        let e = c
            .admin_support_requests(page(2, Some("garbage".into())))
            .await
            .unwrap_err();
        assert_eq!(
            (e.status(), e.code()),
            (400, oxb_kernel_core::codes::INVALID_CURSOR)
        );
    }
}
