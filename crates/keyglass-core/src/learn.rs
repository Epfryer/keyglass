use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

#[derive(Serialize, Deserialize, Default, Clone, Debug)]
pub struct Progress { pub apps: BTreeMap<String, AppProgress> }
#[derive(Serialize, Deserialize, Default, Clone, Debug, PartialEq)]
pub struct AppProgress { pub items: BTreeMap<String, Item> }
#[derive(Serialize, Deserialize, Default, Clone, Debug, PartialEq)]
pub struct Item { pub uses: u32, pub use_days: BTreeSet<u32>, pub lookups: u32, pub last_lookup_day: Option<u32>, pub last_use_day: Option<u32>, pub muted: bool }
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stage { New, Learning, Gold }

impl Progress {
    fn item_mut(&mut self, app: &str, trigger: &str) -> &mut Item { self.apps.entry(app.into()).or_default().items.entry(trigger.into()).or_default() }
    fn item(&self, app: &str, trigger: &str) -> Option<&Item> { self.apps.get(app).and_then(|a| a.items.get(trigger)) }
    pub fn record_lookup(&mut self, app: &str, trigger: &str, day: u32) { let i=self.item_mut(app,trigger); i.lookups+=1; i.last_lookup_day=Some(day); }
    pub fn record_use(&mut self, app: &str, trigger: &str, day: u32) { let i=self.item_mut(app,trigger); i.uses+=1; i.use_days.insert(day); i.last_use_day=Some(day); }
    pub fn mute(&mut self, app: &str, trigger: &str) { self.item_mut(app,trigger).muted=true; }
    /// "Reset my learning progress": forget every app's lookups, uses, gold keys, mutes and the streak.
    pub fn clear(&mut self) { self.apps.clear(); }
    pub fn stage(&self, app: &str, trigger: &str) -> Stage {
        let Some(i)=self.item(app,trigger) else { return Stage::New };
        if i.uses>=5 && i.use_days.len()>=3 && i.last_lookup_day.map_or(true, |d| i.use_days.iter().next_back().is_some_and(|last| d < *last)) { Stage::Gold } else if i.lookups>0 || i.uses>0 { Stage::Learning } else { Stage::New }
    }
    pub fn queue(&self, app: &str) -> Vec<String> {
        let Some(a)=self.apps.get(app) else { return vec![] };
        let mut v: Vec<_>=a.items.iter().filter(|(t,i)| !i.muted && self.stage(app,t)==Stage::Learning).collect();
        v.sort_by(|(ta,a),(tb,b)| b.last_lookup_day.cmp(&a.last_lookup_day).then(b.lookups.cmp(&a.lookups)).then(ta.cmp(tb)));
        v.into_iter().map(|(t,_)| t.clone()).collect()
    }
    pub fn todays_three(&self, app: &str, day: u32, essentials: &[String], candidates: &[String]) -> Vec<String> {
        let mut out=Vec::new(); let mut add=|t: &String| { if out.len()<3 && !out.contains(t) && !self.item(app,t).is_some_and(|i| i.muted) && self.stage(app,t)!=Stage::Gold { out.push(t.clone()); } };
        for t in self.queue(app) { add(&t); }
        for t in essentials { add(t); }
        if !candidates.is_empty() { let start=(day as usize)%candidates.len(); for n in 0..candidates.len() { add(&candidates[(start+n)%candidates.len()]); } }
        out
    }
    pub fn gold(&self, app: &str) -> Vec<String> { self.apps.get(app).map(|a| a.items.keys().filter(|t| self.stage(app,t)==Stage::Gold).cloned().collect()).unwrap_or_default() }
    pub fn weekly_streak(&self, today: u32) -> u32 {
        let weeks: BTreeSet<u32>=self.apps.values().flat_map(|a| a.items.values()).flat_map(|i| i.use_days.iter().map(|d| d/7)).collect();
        let current=today/7; let start=if weeks.contains(&current) { current } else { current.saturating_sub(1) }; let mut n=0; let mut w=start;
        while weeks.contains(&w) { n+=1; if w==0 { break; } w-=1; } n
    }
    pub fn nudges(&self, app: &str) -> Vec<(String,u32)> { self.apps.get(app).map(|a| a.items.iter().filter(|(_,i)| i.lookups>=3 && i.uses==0).map(|(t,i)|(t.clone(),i.lookups)).collect()).unwrap_or_default() }
    pub fn load(path: &Path) -> Progress { std::fs::read_to_string(path).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default() }
    pub fn save(&self, path: &Path) -> std::io::Result<()> { if let Some(p)=path.parent() { std::fs::create_dir_all(p)?; } let tmp=path.with_extension("tmp"); std::fs::write(&tmp,serde_json::to_vec_pretty(self).expect("progress serialization"))?; std::fs::rename(tmp,path) }
}

#[cfg(test)]
mod tests {
 use super::*;
 #[test] fn clear_forgets_every_app_and_the_streak() {
     let mut p=Progress::default();
     for d in [1,2,3,8,9] { p.record_use("a","Ctrl+S",d); }
     p.record_lookup("b","Ctrl+O",9); p.mute("b","Ctrl+P");
     assert!(p.weekly_streak(9)>0);
     p.clear();
     assert!(p.apps.is_empty());
     assert_eq!(p.stage("a","Ctrl+S"),Stage::New);
     assert_eq!(p.weekly_streak(9),0);
     assert!(p.queue("b").is_empty());
 }
 #[test] fn records_and_stages_gold_edges() { let mut p=Progress::default(); assert_eq!(p.stage("a","Ctrl+S"),Stage::New); p.record_lookup("a","Ctrl+S",1); assert_eq!(p.stage("a","Ctrl+S"),Stage::Learning); for d in [1,2,3,3,4] { p.record_use("a","Ctrl+S",d); } assert_eq!(p.stage("a","Ctrl+S"),Stage::Gold); p.record_lookup("a","Ctrl+S",4); assert_eq!(p.stage("a","Ctrl+S"),Stage::Learning); }
 #[test] fn two_days_is_not_gold() { let mut p=Progress::default(); for _ in 0..5 { p.record_use("a","x",1); } p.record_use("a","x",2); assert_eq!(p.stage("a","x"),Stage::Learning); }
 #[test] fn queue_orders_and_excludes_muted() { let mut p=Progress::default(); p.record_lookup("a","old",1); p.record_lookup("a","new",2); p.record_lookup("a","many",1); p.record_lookup("a","many",1); p.mute("a","old"); assert_eq!(p.queue("a"),vec!["new","many"]); }
 #[test] fn todays_three_is_unique_deterministic_rotating_and_filtered() { let mut p=Progress::default(); p.record_use("a","gold",1); for d in [1,2,3,4,5] { p.record_use("a","gold",d); } p.mute("a","mute"); let e=vec!["gold".into(),"mute".into(),"ess".into()]; let c=vec!["a".into(),"b".into(),"c".into(),"d".into()]; let x=p.todays_three("a",1,&e,&c); assert_eq!(x,vec!["ess","b","c"]); assert_eq!(x,p.todays_three("a",1,&e,&c)); assert_ne!(p.todays_three("a",1,&[],&c),p.todays_three("a",2,&[],&c)); }
 #[test] fn gold_and_nudges() { let mut p=Progress::default(); for _ in 0..3 { p.record_lookup("a","x",1); } assert_eq!(p.nudges("a"),vec![("x".into(),3)]); for d in [1,2,3,4,5] { p.record_use("a","g",d); } assert_eq!(p.gold("a"),vec!["g"]); }
 #[test] fn weekly_streak_handles_current_gap() { let mut p=Progress::default(); p.record_use("a","x",1); p.record_use("a","x",8); p.record_use("a","x",15); assert_eq!(p.weekly_streak(20),3); assert_eq!(p.weekly_streak(27),3); p.record_use("a","x",30); assert_eq!(p.weekly_streak(30),1); }
 #[test] fn corrupt_load_and_round_trip() { let d=tempfile::tempdir().unwrap(); let bad=d.path().join("bad.json"); std::fs::write(&bad,"nope").unwrap(); assert!(Progress::load(&bad).apps.is_empty()); let p=Progress::default(); let good=d.path().join("sub/p.json"); p.save(&good).unwrap(); assert_eq!(Progress::load(&good).apps,p.apps); }
}
