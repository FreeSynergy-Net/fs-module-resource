//! A store that lets "another process" write once, right after a stock hold is confirmed and before its writer looks again.

use std::future::Future;
use std::pin::Pin;
use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use fs_objects::traits::{ChangeFeed, ObjectQuery, ObjectRepository};
use fs_objects::{Activity, LogEntry, ObjectId, Query, Result, StoredObject, TursoStore};
use tokio::sync::broadcast;

/// What the other process does, once.
pub type Hook = Pin<Box<dyn Future<Output = ()> + Send>>;

/// Wraps a real store; after the first confirmed stock hold is put, the hook runs before the put returns.
pub struct Twinning {
    inner: Arc<TursoStore>,
    hook: Mutex<Option<Hook>>,
}

impl Twinning {
    pub fn new(inner: Arc<TursoStore>, hook: Hook) -> Arc<Self> {
        Arc::new(Self {
            inner,
            hook: Mutex::new(Some(hook)),
        })
    }

    async fn after(&self, object: &StoredObject) {
        let c = &object.content;
        let confirmed = c.get("fs:state").and_then(|v| v.as_str()) == Some("confirmed");
        let stock = c
            .get("fs:subject")
            .and_then(|v| v.as_str())
            .is_some_and(|s| s.starts_with("stock:"));
        if confirmed && stock {
            let hook = self.hook.lock().unwrap().take();
            if let Some(h) = hook {
                h.await;
            }
        }
    }
}

#[async_trait]
impl ObjectRepository for Twinning {
    async fn put(&self, object: StoredObject, actor: &str) -> Result<Activity> {
        let copy = object.clone();
        let done = ObjectRepository::put(&*self.inner, object, actor).await?;
        self.after(&copy).await;
        Ok(done)
    }
    async fn put_and_log(
        &self,
        object: StoredObject,
        actor: &str,
        extra: Vec<LogEntry>,
    ) -> Result<Vec<Activity>> {
        let copy = object.clone();
        let done = ObjectRepository::put_and_log(&*self.inner, object, actor, extra).await?;
        self.after(&copy).await;
        Ok(done)
    }
    async fn get(&self, id: ObjectId) -> Result<Option<StoredObject>> {
        ObjectRepository::get(&*self.inner, id).await
    }
    async fn delete(&self, id: ObjectId, actor: &str) -> Result<Activity> {
        ObjectRepository::delete(&*self.inner, id, actor).await
    }
}

#[async_trait]
impl ObjectQuery for Twinning {
    async fn query(&self, query: &Query) -> Result<Vec<StoredObject>> {
        ObjectQuery::query(&*self.inner, query).await
    }
    async fn count(&self, query: &Query) -> Result<usize> {
        ObjectQuery::count(&*self.inner, query).await
    }
}

impl ChangeFeed for Twinning {
    fn subscribe(&self) -> broadcast::Receiver<Activity> {
        ChangeFeed::subscribe(&*self.inner)
    }
}
