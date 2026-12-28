// In-memory search. Keep indices tied to the visible model, never persist queries.
const ACTIONS: &[(&str, &str, &str, &str)] = &[
    ("play","Відтворення / пауза","Play / pause","space пробіл грати"),
    ("next","Наступний трек","Next track","пропустити skip"),
    ("prev","Попередній трек","Previous track","назад"),
    ("lyrics","Текст пісні","Lyrics","караоке слова karaoke"),
    ("queue","Черга","Queue","up next далі"),
    ("shuffle","Перемішати","Shuffle","random"),
    ("repeat","Повтор","Repeat","loop"),
    ("mute","Увімкнути / вимкнути звук","Toggle mute","volume гучність"),
    ("mini","Мініплеєр","Mini player","compact"),
    ("search","Пошук музики","Search music","find знайти"),
    ("home","Головна","Home",""),
    ("library","Бібліотека","Library","playlist плейлисти"),
    ("wrapped","Wrapped","Wrapped","stats статистика"),
    ("wave","Wave","Wave","мікс mix"),
    ("0","Загальні","General","language updates tour мова оновлення знайомство"),
    ("1","Вигляд","Appearance","theme glass motion font navigation dock blur тема теми скло анімації шрифт док колір вигляд фон навігація"),
    ("2","Сторінки","Pages","widgets layout віджети редактор"),
    ("3","Відтворення","Playback","sound audio output speed volume crossfade звук швидкість пристрій гучність"),
    ("4","Підключення","Connections","акаунт account spotify apple"),
    ("5","Discord RPC","Discord RPC","presence статус"),
    ("6","Тексти й відео","Lyrics and video","cinema captions karaoke оверлей кіно субтитри відеофон"),
    ("7","Дані й копії","Data and backup","local export import локальні файли копія експорт імпорт"),
];
fn clean(s:&str)->String {
    s.to_lowercase().split(|c:char|!c.is_alphanumeric()).filter(|s|!s.is_empty()).collect::<Vec<_>>().join(" ")
}
fn swap(s:&str)->String {
    let a="qwertyuiop[]asdfghjkl;'zxcvbnm,.";
    let b="йцукенгшщзхїфівапролджєячсмитьбю";
    s.chars().map(|c|a.chars().zip(b.chars()).find_map(|(u,v)|if c==u{Some(v)}else if c==v{Some(u)}else{None}).unwrap_or(c)).collect()
}
fn near(a:&str,b:&str)->bool {
    let a:Vec<_>=a.chars().collect();
    let b:Vec<_>=b.chars().collect();
    if a.len()<4 || a.len().abs_diff(b.len())>1{return false}
    let (s,l)=if a.len()<=b.len(){(&a,&b)}else{(&b,&a)};
    let Some(i)=s.iter().zip(l).position(|(x,y)|x!=y) else{return true};
    if l.len()!=s.len(){return s[i..]==l[i+1..]}
    s[i+1..]==l[i+1..] || (i+1<s.len() && s[i]==l[i+1] && s[i+1]==l[i] && s[i+2..]==l[i+2..])
}
fn score(q:&str,hay:&str)->Option<u8>{
    if q.is_empty() || hay.starts_with(q){return Some(0)}
    if hay.contains(q){return Some(1)}
    if q.split_whitespace().all(|w|hay.contains(w)){return Some(2)}
    if q.len()<=80 && q.split_whitespace().all(|w|hay.contains(w)||hay.split_whitespace().any(|v|near(w,v))){return Some(4)}
    None
}
fn rank(q:&str,alt:&str,value:&str)->Option<u8>{
    let h=clean(value);
    score(q,&h).into_iter().chain(score(alt,&h).filter(|_|!alt.is_empty()).map(|s|s+2)).min()
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]fn layout(){assert_eq!(swap("ntvf"),"тема");assert_eq!(swap("зфгіу"),"pause");}
    #[test]fn errors(){assert!(near("lyrcis","lyrics"));assert!(near("плеєр","плеер"));assert!(near("навігаці","навігація"));assert!(!near("pa","po"));assert!(!near("lyrics","glass"));}
    #[test]fn order(){assert!(score("night","night drive")<score("night","late night"));assert_eq!(score("drive night","night drive"),Some(2));}
    #[test]fn blank_swapped(){assert!(rank("999","","aurora").is_none());}
}

pub(super) struct Query { main:String, alternate:String, latin:String }
impl Query {
    pub fn new(text:&str)->Self{
        let lower=text.to_lowercase();
        Self{ main:clean(&lower), alternate:clean(&swap(&lower)), latin:clean(&crate::desktop::latin(&lower)) }
    }
    pub fn score(&self,value:&str)->Option<u8>{
        let exact=rank(&self.main,&self.alternate,value);
        if exact.is_some_and(|x|x<=1) || self.latin.is_empty() {return exact}
        if self.latin==self.main && value.is_ascii() {return exact}
        let latin=clean(&crate::desktop::latin(value));
        exact.into_iter().chain(score(&self.latin,&latin).map(|x|x+2)).min()
    }
}

pub fn bind(w:&crate::App){
    use slint::{ComponentHandle,Model,ModelRc,VecModel};
    let weak=w.as_weak();
    w.on_palette_find(move |input,tracks|{
        let Some(w)=weak.upgrade() else{return};
        let uk=w.get_uk_recap();
        let lower=input.to_lowercase();
        let q=clean(&lower);let alt=clean(&swap(&lower));
        let query=Query::new(&input);
        let mut hits=Vec::new();
        if tracks{
            for (idx,r) in w.get_songs().iter().enumerate(){
                if r.collection {continue}
                if let Some(n)=query.score(&format!("{} {}",r.title,r.by)){
                    hits.push((n,crate::QuickHit{caption:r.title,detail:r.by,command:"item".into(),idx:idx as i32}));
                }
            }
        }else{
            for &(cmd,ua,en,tags) in ACTIONS{
                let section=cmd.parse::<i32>().ok();
                let kind=match(section.is_some(),uk){(true,true)=>"Налаштування",(true,false)=>"Settings",(false,true)=>"Команда",(false,false)=>"Command"};
                let title=if uk{ua}else{en};
                if let Some(n)=rank(&q,&alt,&format!("{title} {en} {ua} {tags} {kind}")){
                    hits.push((n,crate::QuickHit{caption:title.into(),detail:kind.into(),command:if section.is_some(){"settings"}else{cmd}.into(),idx:section.unwrap_or(0)}));
                }
            }
        }
        hits.sort_by_key(|h|h.0);
        let rows=hits.into_iter().take(100).map(|h|h.1).collect::<Vec<_>>();
        w.set_quick_hits(ModelRc::new(VecModel::from(rows)));
    });
}