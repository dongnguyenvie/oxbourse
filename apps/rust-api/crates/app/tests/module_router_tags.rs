//! OXB-15.37 (ENG-441, ENG-585): each exchange module's router exposes its operations under its
//! own tag, `<module>` for members and `admin-<module>` for staff, whose operations start with
//! `admin` and live under `/admin`. Builds the modules offline: no database.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use oxb_app::modules::build;
use oxb_app::{Runtime, offline_config};
use serde_json::Value;

const MODULES: [&str; 6] = [
    "apikeys",
    "faucet",
    "futures",
    "marketdata",
    "spot",
    "wallet",
];

#[tokio::test]
async fn each_exchange_router_tags_its_operations_with_its_module() {
    let rt = Runtime::offline(offline_config().unwrap()).unwrap();
    let modules = build(&rt.deps).unwrap();
    for name in MODULES {
        let module = modules.iter().find(|m| m.name() == name).unwrap();
        let doc = serde_json::to_value(module.openapi()).unwrap();
        let staff = format!("admin-{name}");
        let mut count = 0;
        for (path, item) in doc["paths"].as_object().unwrap() {
            for op in item.as_object().unwrap().values() {
                let id = op["operationId"].as_str().unwrap();
                let tags: Vec<&str> = op["tags"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .filter_map(Value::as_str)
                    .collect();
                let admin = path.starts_with("/admin/");
                let want = if admin { staff.as_str() } else { name };
                assert_eq!(tags, [want], "{name}: {id} at {path}");
                assert_eq!(id.starts_with("admin"), admin, "{name}: {id} at {path}");
                count += 1;
            }
        }
        assert!(count > 0, "{name} exposes no operation");
    }
}
