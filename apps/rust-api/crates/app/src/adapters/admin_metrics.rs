//! `oxb_mod_admin` consumes the counts of the modules that own the dashboard metrics (ENG-567,
//! ENG-583): users, chats, moderation, safety and subscriptions. Photos are not a source.

use std::collections::BTreeMap;
use std::sync::Arc;

use async_trait::async_trait;
use oxb_kernel_core::AppError;
use oxb_kernel_core::enums::AdminMetric;
use oxb_kernel_platform::Deps;
use oxb_mod_admin::app::{MetricDay, MetricSource, MetricValue};
use oxb_mod_chats::ChatsProvider;
use oxb_mod_moderation::ModerationProvider;
use oxb_mod_subscriptions::SubscriptionsProvider;

/// REPORTS: the reports filed in the day, one per report.
struct ReportsSource {
    safety: oxb_mod_safety::SafetyProvider,
    db: oxb_kernel_db::Db,
}

#[async_trait]
impl MetricSource for ReportsSource {
    fn metrics(&self) -> Vec<AdminMetric> {
        vec![AdminMetric::Reports]
    }

    async fn compute(
        &self,
        day: &MetricDay,
        _snapshots: bool,
    ) -> Result<Vec<MetricValue>, AppError> {
        let reporters = self
            .safety
            .moderation()
            .reporters_between(self.db.conn(), day.start, day.end)
            .await?;
        Ok(vec![MetricValue {
            metric: AdminMetric::Reports,
            dimensions: Default::default(),
            value: reporters.len() as f64,
        }])
    }
}

/// BANS: the members banned in the day, one per BAN action.
struct BansSource(ModerationProvider);

#[async_trait]
impl MetricSource for BansSource {
    fn metrics(&self) -> Vec<AdminMetric> {
        vec![AdminMetric::Bans]
    }

    async fn compute(
        &self,
        day: &MetricDay,
        _snapshots: bool,
    ) -> Result<Vec<MetricValue>, AppError> {
        let banned = self.0.banned_between(day.start, day.end).await?;
        Ok(vec![MetricValue {
            metric: AdminMetric::Bans,
            dimensions: Default::default(),
            value: banned.len() as f64,
        }])
    }
}

/// MESSAGES and FIRST_MESSAGES (ADM-40).
struct ChatsSource(Arc<ChatsProvider>);

#[async_trait]
impl MetricSource for ChatsSource {
    fn metrics(&self) -> Vec<AdminMetric> {
        vec![AdminMetric::Messages, AdminMetric::FirstMessages]
    }

    async fn compute(
        &self,
        day: &MetricDay,
        _snapshots: bool,
    ) -> Result<Vec<MetricValue>, AppError> {
        let messages = self.0.messages_between(day.start, day.end).await?;
        let first = self.0.first_messages_between(day.start, day.end).await?;
        Ok(vec![
            MetricValue {
                metric: AdminMetric::Messages,
                dimensions: Default::default(),
                value: messages as f64,
            },
            MetricValue {
                metric: AdminMetric::FirstMessages,
                dimensions: Default::default(),
                value: first as f64,
            },
        ])
    }
}

/// DAU / WAU / MAU (snapshots, DAU also per platform), sign-ups (also per first-session platform)
/// and onboarding completions (ADM-40..42). The platform of a session is auth's.
struct MembersSource {
    members: Arc<oxb_mod_users::MemberMetricsProvider>,
    platforms: Arc<oxb_mod_auth::PlatformReadsProvider>,
}

#[async_trait]
impl MetricSource for MembersSource {
    fn metrics(&self) -> Vec<AdminMetric> {
        vec![
            AdminMetric::Dau,
            AdminMetric::Wau,
            AdminMetric::Mau,
            AdminMetric::SignUps,
            AdminMetric::OnboardingCompletions,
        ]
    }

    async fn compute(
        &self,
        day: &MetricDay,
        snapshots: bool,
    ) -> Result<Vec<MetricValue>, AppError> {
        let mut out = Vec::new();
        let total = |metric: AdminMetric, value: i64| MetricValue {
            metric,
            dimensions: Default::default(),
            value: value as f64,
        };
        let by_platform = |metric: AdminMetric, platform: String, value: i64| MetricValue {
            metric,
            dimensions: [("platform".to_owned(), platform)].into(),
            value: value as f64,
        };
        if snapshots {
            let (dau, wau, mau) = self.members.active_counts(day.start).await?;
            out.push(total(AdminMetric::Dau, dau));
            out.push(total(AdminMetric::Wau, wau));
            out.push(total(AdminMetric::Mau, mau));
            for (platform, users) in self.platforms.active_users_by_platform(day.start).await? {
                out.push(by_platform(AdminMetric::Dau, platform, users));
            }
        }
        // Sign-ups by the platform of the member's first session; members without one only count
        // in the total.
        let sign_ups = self.members.sign_up_ids(day.start, day.end).await?;
        out.push(total(AdminMetric::SignUps, sign_ups.len() as i64));
        let mut per_platform: BTreeMap<String, i64> = BTreeMap::new();
        for platform in self
            .platforms
            .first_platforms(&sign_ups)
            .await?
            .into_values()
        {
            *per_platform.entry(platform).or_default() += 1;
        }
        for (platform, n) in per_platform {
            out.push(by_platform(AdminMetric::SignUps, platform, n));
        }
        let onboarded = self
            .members
            .onboarding_completions(day.start, day.end)
            .await?;
        out.push(total(AdminMetric::OnboardingCompletions, onboarded));
        Ok(out)
    }
}

/// ACTIVE_SUBSCRIPTIONS and REVENUE.
struct SubscriptionsSource(SubscriptionsProvider);

#[async_trait]
impl MetricSource for SubscriptionsSource {
    fn metrics(&self) -> Vec<AdminMetric> {
        self.0.metrics()
    }

    async fn compute(
        &self,
        day: &MetricDay,
        _snapshots: bool,
    ) -> Result<Vec<MetricValue>, AppError> {
        Ok(self
            .0
            .compute_metrics(&day.date, day.start, day.end)
            .await?
            .into_iter()
            .map(|r| MetricValue {
                metric: r.metric,
                dimensions: r.dimensions,
                value: r.value,
            })
            .collect())
    }
}

/// The sources `AdminModule::with_metric_sources` computes the dashboard from.
pub fn metric_sources(deps: &Deps) -> Vec<Arc<dyn MetricSource>> {
    vec![
        Arc::new(MembersSource {
            members: oxb_mod_users::member_metrics(deps),
            platforms: oxb_mod_auth::platform_reads(deps),
        }),
        Arc::new(ChatsSource(oxb_mod_chats::provider(deps))),
        Arc::new(ReportsSource {
            safety: oxb_mod_safety::provider(deps),
            db: deps.db.clone(),
        }),
        Arc::new(BansSource(oxb_mod_moderation::provider(deps))),
        Arc::new(SubscriptionsSource(oxb_mod_subscriptions::provider(deps))),
    ]
}
