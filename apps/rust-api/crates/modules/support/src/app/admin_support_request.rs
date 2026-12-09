use oxb_kernel_core::AppError;

use super::{Row, UseCases};

impl UseCases {
    /// One request for the admin console with its requester and screenshot URL (APP-20).
    pub async fn admin_support_request(&self, id: &str) -> Result<Row, AppError> {
        self.load_row(id).await
    }
}

#[cfg(test)]
mod tests {
    use oxb_kernel_core::enums::SupportCategory;

    use crate::app::testing::Harness;

    #[tokio::test]
    async fn admin_support_request_rules() {
        let h = Harness::new();
        let r = h.request(None, Some("a@b.dev"), SupportCategory::Other);
        assert_eq!(
            h.cases
                .admin_support_request(&r.id)
                .await
                .unwrap()
                .request
                .id,
            r.id
        );
        for id in ["nope", &oxb_kernel_core::ids::new_string()] {
            let e = h.cases.admin_support_request(id).await.unwrap_err();
            assert_eq!(e.status(), 404, "{id}");
        }
    }
}
