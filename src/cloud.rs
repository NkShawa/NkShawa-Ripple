use super::*;
use crate::platform::CommandExt;
use std::{io::Write, process::Stdio};

fn execute(req: &Value) -> Option<Value> {
    let root = bridge::home();
    let mut worker = crate::profiles::worker(root.join(crate::platform::PYTHON))
        .creation_flags(0x08000000)
        .current_dir(root)
        .args(["-I", "-B", "-X", "utf8", "-c", include_str!("cloud.py")])
        .stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null())
        .spawn().ok()?;
    let sent = writeln!(worker.stdin.take()?, "{}", req);
    let output = worker.wait_with_output().ok()?;
    sent.ok()?;
    serde_json::from_slice(&output.stdout).ok()
}

impl Player {
    pub(super) fn cloud_action(&mut self, w:&App, action:&str, index:usize) {
        if cfg!(feature="lab") {return;}
        if w.get_cloud_busy() { return; }
        if !w.get_logged_in() || w.get_reconnect() {
            w.set_login_pane(true);
            return;
        }
        let track = self.list.get(w.get_picking() as usize);
        let mut video = track.map(|t|t.id.clone()).unwrap_or_default();
        if action=="rename" || (action=="create" && !w.get_choosing()) {video.clear();}
        let playlist = if action == "append" {
            let Some(p)=self.pins.get(index) else{return};
            p.id.clone()
        } else if matches!(action,"rename"|"remove"|"first") && self.page.kind=="playlist" {
            self.page.id.clone()
        } else {String::new()};
        let req=json!({"action":action,"video":video,"playlist":playlist,
            "title":w.get_new_title().as_str(),"account":w.get_account_name().as_str()});
        let post=self.post.clone();
        self.cloud_seq=self.cloud_seq.wrapping_add(1);
        let seq=self.cloud_seq;
        w.set_cloud_busy(true);
        w.set_making(false);
        w.set_picking(-1);
        self.note(w,&language::text(w,"Updating…"));
        std::thread::spawn(move||{
            let result=execute(&req).unwrap_or_else(||json!({"ok":false,"message":"Change not confirmed"}));
            let _=post.send(json!({"op":"cloud-result","seq":seq,"result":result,
                "title":req["title"],"action":req["action"],"playlist":req["playlist"]}));
        });
    }

    pub(super) fn cloud_result(&mut self,w:&App,v:&Value) {
        if v["seq"].as_u64()!=Some(self.cloud_seq){return}
        w.set_cloud_busy(false);
        let action=strval(v,"action");
        if v["result"]["ok"]==true {
            if matches!(action,"dislike"|"neutral"){
                self.send(w,json!({"op":"ratings"}));
            }
            if matches!(action,"create"|"rename"|"append"|"first"|"remove"){
                self.send(w,json!({"op":"library","seq":2,"refresh":true}));
            }
            let refresh = match self.page.kind.as_str(){
                "library"|"songs"=>true,
                "likes"=>matches!(action,"dislike"|"neutral"),
                "playlist"=> self.page.id==strval(v,"playlist") ||
                    (matches!(self.page.id.as_str(),"LM"|"VLLM") && matches!(action,"dislike"|"neutral")),
                _=>false
            };
            if refresh {
                let mut page=self.page.clone();
                if action=="rename" {page.name=strval(v,"title").trim().to_owned();}
                self.change(w,page,false,true);
            }
        }
        self.note(w,&language::text(w,strval(&v["result"],"message")));
    }
}
