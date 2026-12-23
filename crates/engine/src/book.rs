use crate::{
    Result, config,
    import::{self, Profile},
    label, new_id,
    subscription::{self, Group, Prepared},
};
use chuma_model::*;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

#[derive(Clone, Serialize, Deserialize)]
pub struct Book {
    pub version: u16,
    pub groups: Vec<Group>,
    pub selected: Option<String>,
    pub settings: Settings,
    pub routing: Routing,
}
fn missing_entry() -> crate::Diagnostic {
    "Сервер используется как первый узел цепочки. Выберите другой узел или отключите цепочку в настройках подключения.".into()
}
impl Default for Book {
    fn default() -> Self {
        Self {
            version: 1,
            groups: Vec::new(),
            selected: None,
            settings: Settings::default(),
            routing: Routing::default(),
        }
    }
}
impl Book {
    pub fn from_bytes(raw: &[u8]) -> Result<Self> {
        let mut book: Self = serde_json::from_slice(raw).map_err(
            |_| "Не удалось прочитать профили Chuma Connect. Файл оставлен без изменений.",
        )?;
        if book.version != 1 {
            return Err("Версия хранилища не поддерживается.".into());
        }
        let mut ids = HashSet::new();
        for group in &mut book.groups {
            if group.profiles.len() > MAX_NODES
                || !ids.insert(group.id.clone())
                || group.refresh_hours > 720
            {
                return Err("Некорректная запись подписки.".into());
            }
            group.name = label(&group.name)?;
            if let Some(u) = &group.url {
                subscription::url_for(u)?;
            }
            subscription::validate_agent(&group.agent)?;
            for p in &mut group.profiles {
                if !ids.insert(p.id.clone()) {
                    return Err("Повторяющийся идентификатор профиля.".into());
                }
                p.name = label(&p.name)?;
                if let Some(n) = &p.nickname {
                    p.nickname = Some(label(n)?);
                }
                import::check(&p.config)?;
            }
        }
        config::validate_settings(&book.settings)?;
        config::validate_routing(&book.routing)?;
        book.require_entry()?;
        book.normalize();
        Ok(book)
    }

    pub fn snapshot(&self) -> Snapshot {
        let mask = self.settings.mask_hosts;
        Snapshot {
            sources: self
                .groups
                .iter()
                .map(|g| g.info_in(mask, self.settings.language))
                .collect(),
            servers: self
                .groups
                .iter()
                .flat_map(|g| g.profiles.iter().map(move |p| p.info(&g.id, mask)))
                .collect(),
            selected: self.selected.clone(),
            settings: self.settings.clone(),
            routing: self.routing.clone(),
            ..Snapshot::default()
        }
    }

    pub fn normalize(&mut self) {
        if !self
            .selected
            .as_ref()
            .is_some_and(|s| self.profile(s).is_ok())
        {
            self.selected = self
                .groups
                .iter()
                .find_map(|g| g.profiles.first().map(|p| p.id.clone()))
        }
    }
    // A missing entry hop must never silently turn a chain into a direct connection.
    pub(crate) fn require_entry(&self) -> Result<()> {
        self.via().map(|_| ()).map_err(|_| missing_entry())
    }
    pub fn group(&self, id: &str) -> Result<&Group> {
        self.groups
            .iter()
            .find(|g| g.id == id)
            .ok_or_else(|| "Группа не найдена.".into())
    }
    pub fn group_mut(&mut self, id: &str) -> Result<&mut Group> {
        self.groups
            .iter_mut()
            .find(|g| g.id == id)
            .ok_or_else(|| "Группа не найдена.".into())
    }
    pub fn profile(&self, id: &str) -> Result<&Profile> {
        self.groups
            .iter()
            .flat_map(|g| &g.profiles)
            .find(|p| p.id == id)
            .ok_or_else(|| "Сервер не найден.".into())
    }
    pub fn profile_mut(&mut self, id: &str) -> Result<&mut Profile> {
        self.groups
            .iter_mut()
            .flat_map(|g| &mut g.profiles)
            .find(|p| p.id == id)
            .ok_or_else(|| "Сервер не найден.".into())
    }
    pub fn active_route(&self) -> Result<&Route> {
        self.routing
            .active()
            .ok_or_else(|| "Не выбран профиль маршрутизации.".into())
    }
    pub fn via(&self) -> Result<Option<&Profile>> {
        self.settings
            .via
            .as_deref()
            .map(|s| self.profile(s))
            .transpose()
    }

    pub fn add(&mut self, mut draft: Prepared, name: &str) -> Result<()> {
        if !name.trim().is_empty() {
            draft.group.name = label(name)?;
        }
        if let Some(url) = &draft.group.url
            && self
                .groups
                .iter()
                .any(|g| g.url.as_ref() == Some(url) && Some(&g.id) != draft.replaces.as_ref())
        {
            return Err("Эта подписка уже добавлена. Обновите её в разделе «Источники».".into());
        }
        if let Some(old) = draft.replaces {
            let entry = self.settings.via.clone();
            let existing = self.group_mut(&old)?;
            draft.group.reconcile(existing);
            if entry.as_ref().is_some_and(|id| {
                existing.profiles.iter().any(|p| &p.id == id)
                    && !draft.group.profiles.iter().any(|p| &p.id == id)
            }) {
                return Err(missing_entry());
            }
            *existing = draft.group;
        } else {
            self.groups.push(draft.group);
        }
        self.normalize();
        Ok(())
    }
    pub fn edit(&mut self, id: &str, raw: &str) -> Result<()> {
        if self
            .groups
            .iter()
            .any(|g| g.url.is_some() && g.profiles.iter().any(|p| p.id == id))
        {
            return Err("Сначала создайте локальную копию сервера из подписки.".into());
        }
        if raw.len() > 512 * 1024 {
            return Err("Конфигурация превышает 512 КБ.".into());
        }
        let v: serde_json::Value =
            serde_json::from_str(raw).map_err(|e| crate::Diagnostic::json(e.line(), e.column()))?;
        let name = v["tag"].as_str().unwrap_or("").to_string();
        let mut edited = Profile::new(&name, v, None)?;
        let old = self.profile_mut(id)?;
        edited.id = old.id.clone();
        edited.favorite = old.favorite;
        if name.trim().is_empty() {
            edited.name = old.title().to_string()
        }
        *old = edited;
        Ok(())
    }
    pub fn duplicate(&mut self, id: &str) -> Result<()> {
        let mut profile = self.profile(id)?.clone();
        profile.id = new_id();
        let language = self.settings.language;
        let copy = language.text("копия", "copy");
        let group = language.text("Мои серверы", "My servers");
        profile.nickname = Some(label(&format!("{} · {copy}", profile.title()))?);
        profile.favorite = false;
        let target = if let Some(g) = self
            .groups
            .iter_mut()
            .find(|g| g.url.is_none() && g.name == group && g.profiles.len() < MAX_NODES)
        {
            g
        } else {
            self.groups.push(Group::local(group.into()));
            self.groups.last_mut().unwrap()
        };
        target.profiles.push(profile);
        Ok(())
    }
    pub fn delete(&mut self, ids: &[String]) -> Result<()> {
        let ids: HashSet<_> = ids.iter().collect();
        if ids.is_empty() || ids.iter().any(|id| self.profile(id).is_err()) {
            return Err("Выберите существующий сервер.".into());
        }
        if self
            .settings
            .via
            .as_ref()
            .is_some_and(|id| ids.contains(id))
        {
            return Err(missing_entry());
        }
        for g in &mut self.groups {
            g.profiles.retain(|p| !ids.contains(&p.id));
        }
        self.groups
            .retain(|g| g.url.is_some() || !g.profiles.is_empty());
        self.normalize();
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::subscription::prepare;
    #[test]
    fn refresh_preserves_favorites_and_selection_and_invalidates_changed_latency() {
        let mut db = Book::default();
        let draft = Import {
            name: "Source".into(),
            content: "socks://a:test@host:1081#NL\nsocks://b:test@host:1082#DE".into(),
            ..Default::default()
        };
        db.add(prepare(draft.clone(), None).unwrap(), "").unwrap();
        let old = db.selected.clone().unwrap();
        let p = db.profile_mut(&old).unwrap();
        p.favorite = true;
        p.nickname = Some("Любимый".into());
        p.latency = Some(55);
        let update = Import {
            source: Some(db.groups[0].id.clone()),
            content: "socks://b:test@host:1082#DE\nsocks://a:changed@host:1081#NL".into(),
            ..draft
        };
        db.add(prepare(update, None).unwrap(), "").unwrap();
        assert_eq!(db.selected.as_deref(), Some(old.as_str()));
        let p = db.profile(&old).unwrap();
        assert_eq!(p.title(), "Любимый");
        assert!(p.favorite);
        assert!(p.latency.is_none());
        db.delete(&[old.clone(), db.groups[0].profiles[0].id.clone()])
            .unwrap();
        assert!(db.selected.is_none());
        assert!(db.groups.is_empty());
    }
    #[test]
    fn entry_is_not_removed_implicitly() {
        let mut book = Book::default();
        let data = Import {
            content: "socks://first:1080\nsocks://last:1080".into(),
            ..Default::default()
        };
        book.add(prepare(data, None).unwrap(), "").unwrap();
        let entry = book.groups[0].profiles[0].id.clone();
        book.settings.via = Some(entry.clone());
        assert!(book.delete(std::slice::from_ref(&entry)).is_err());
        let update = Import {
            source: Some(book.groups[0].id.clone()),
            content: "socks://last:1080".into(),
            ..Default::default()
        };
        assert!(book.add(prepare(update, None).unwrap(), "").is_err());
        assert_eq!(book.via().unwrap().unwrap().id, entry);
        book.settings.via = None;
        book.delete(&[entry]).unwrap();
        assert_eq!(book.groups[0].profiles.len(), 1);
    }
    #[test]
    fn masked_snapshot_hides_default_group_host() {
        let mut b = Book::default();
        let draft = Import {
            content: "socks://private.example.org:1080".into(),
            ..Default::default()
        };
        b.add(prepare(draft, None).unwrap(), "").unwrap();
        let group = &mut b.groups[0];
        let serialized = |g: &Group| serde_json::to_string(&g.info(true)).unwrap();
        assert!(!serialized(group).contains("private.example.org"));
        group.name = "My PRIVATE.example.org".into();
        group.url = Some("https://private.example.org/key".into());
        assert!(
            !serialized(group)
                .to_lowercase()
                .contains("private.example.org")
        );
    }
    #[test]
    fn bad_import_does_not_change_live_data() {
        let mut db = Book::default();
        let draft = Import {
            content: "http://user:pass@server.invalid:443#Profile".into(),
            ..Default::default()
        };
        db.add(prepare(draft, None).unwrap(), "").unwrap();
        let snapshot = db.snapshot();
        let id = db.selected.clone().unwrap();
        assert!(db.edit(&id, "invalid").is_err());
        assert_eq!(snapshot, db.snapshot());
        let serialized = serde_json::to_string(&snapshot).unwrap();
        assert!(!serialized.contains("user:pass"));
    }
}
