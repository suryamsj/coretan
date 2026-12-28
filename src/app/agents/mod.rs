//! Melayani AI agent yang masuk lewat `crate::agent`: kapan boleh mengubah, dan cara membatalkannya.
mod arguments;
mod change;
mod look;

use super::App;
use crate::agent::link::{self, Call, Host};
use crate::agent::{Reply, text_part};
use crate::domain::Doc;
use crate::lang::{tr, trf};
use crate::platform::versions::Why;
use egui::Context;
use serde_json::Value;
use std::path::PathBuf;
use std::time::Instant;

#[derive(Default)]
pub struct Agents {
    /// Tempat alamat sambungannya ditulis; `None` = agent nggak bisa masuk.
    pub dir: Option<PathBuf>,
    host: Option<Host>,
    /// Yang ditulis di perintah untuk agent.
    pub program: PathBuf,
    /// Kenapa sambungannya gagal dibuka.
    pub problem: Option<String>,
    waiting: Vec<Call>,
    /// Kapan terakhir ada agent yang memakai Coretan.
    pub last: Option<Instant>,
    focused: bool,
    /// Sudah ada satu frame yang digambar; sebelum itu hurufnya belum bisa diukur.
    pub ready: bool,
    /// Revisi setelah perubahan terakhir dari agent, dan berapa langkah berturut-turut.
    /// Revisinya beda = orangnya sudah mengubah sesuatu.
    streak: Option<(u64, usize)>,
}

const READS: &[&str] = &["read_canvas", "see_canvas", "list_shapes", "simulate"];

impl App {
    /// Dipanggil tiap frame, juga saat jendelanya nggak kelihatan.
    pub fn serve_agents(&mut self, ctx: &Context) {
        self.open_door(ctx);
        let a = &mut self.agents;
        let Some(host) = &a.host else { return };
        a.waiting.extend(host.take());
        if a.waiting.is_empty() || !a.ready {
            return;
        }
        for call in std::mem::take(&mut self.agents.waiting) {
            if call.expired() {
                continue;
            }
            // Urutannya dijaga: yang membaca pun menunggu perubahan sebelum dia.
            let queued = !self.agents.waiting.is_empty();
            if queued || !READS.contains(&call.tool.as_str()) && self.person_is_busy(ctx) {
                self.agents.waiting.push(call);
                continue;
            }
            self.agents.last = Some(Instant::now());
            let reply = self.agent_call(ctx, &call.tool, call.args.clone());
            call.answer(reply);
            ctx.request_repaint();
        }
        if !self.agents.waiting.is_empty() {
            ctx.request_repaint_after_secs(0.2);
        }
    }

    /// Buka atau tutup sambungannya mengikuti pengaturan.
    fn open_door(&mut self, ctx: &Context) {
        let a = &mut self.agents;
        if !self.prefs.agents {
            // Yang masih menunggu ikut dibuang, jadi agent-nya langsung dapat jawaban.
            (a.host, a.problem) = (None, None);
            a.waiting.clear();
            return;
        }
        let Some(dir) = &a.dir else { return };
        if a.host.is_none() && a.problem.is_none() {
            let waker = ctx.clone();
            match Host::start(dir, move || waker.request_repaint()) {
                Ok(host) => {
                    a.program = link::program(Some(dir));
                    a.host = Some(host);
                }
                Err(e) => a.problem = Some(e.to_string()),
            }
        }
        // Dengan beberapa jendela, agent masuk ke yang terakhir dipakai orangnya.
        let focused = ctx.input(|i| i.raw.focused);
        if focused
            && !a.focused
            && let Some(host) = &a.host
        {
            let _ = host.claim();
        }
        a.focused = focused;
    }

    pub fn agents_can_enter(&self) -> bool {
        self.agents.host.is_some()
    }

    /// Jangan mengubah apa pun di tengah orangnya menggeser, mengetik, atau presentasi.
    fn person_is_busy(&self, ctx: &Context) -> bool {
        !self.canvas.is_idle()
            || self.editor.editing.is_some()
            || self.session.pending.is_some()
            || self.show.is_some()
            || ctx.input(|i| i.pointer.any_down())
            || ctx.egui_wants_keyboard_input()
    }

    pub fn agent_call(&mut self, ctx: &Context, tool: &str, args: Value) -> Reply {
        let done = match tool {
            "read_canvas" => self.agent_read(args).map(json_part),
            "see_canvas" => self.agent_see(ctx, args),
            "list_shapes" => look::list_shapes(args).map(json_part),
            "simulate" => self.agent_simulate(args).map(json_part),
            "undo" => self.agent_undo(ctx).map(|()| vec![text_part("Your last change was taken back.")]),
            _ => self.agent_change(ctx, tool, args).map(json_part),
        };
        match done {
            Ok(content) => Reply { content, failed: false },
            Err(why) => Reply::error(why),
        }
    }

    /// Satu panggilan jadi satu langkah undo. Kalau gagal di tengah, nggak ada yang berubah.
    fn agent_change(&mut self, ctx: &Context, tool: &str, args: Value) -> Result<Value, String> {
        self.agent_settle(ctx);
        let before = self.editor.doc.clone();
        let (page, selection, using) = (self.editor.page, self.editor.selection.clone(), self.editor.tool);
        let result = self.agent_edit(ctx, tool, args);
        self.editor.tool = using;
        if result.is_err() {
            self.editor.put_back(before, page, selection);
            return result;
        }
        // Yang lagi dipilih orangnya tetap, asal masih ada di halaman yang sama.
        let same_page = self.editor.page == page;
        let kept = selection.into_iter().filter(|i| same_page && self.editor.get(*i).is_some()).collect();
        self.editor.selection = kept;
        let started = self.editor.revision();
        self.agent_settle(ctx);
        if self.editor.doc != before {
            self.agent_changed(before, started);
        }
        result
    }

    fn agent_changed(&mut self, before: Doc, started: u64) {
        let going = self.agents.streak.filter(|s| s.0 == started);
        if going.is_none() {
            self.keep_before_agent(&before);
            self.notify(tr("An AI is changing this diagram. Undo takes it back."));
        }
        self.agents.streak = Some((self.editor.revision(), going.map_or(0, |s| s.1) + 1));
        // Jendelanya bisa lagi nggak kelihatan, jadi jangan menunggu frame berikutnya.
        self.write_recovery();
    }

    fn keep_before_agent(&mut self, before: &Doc) {
        if self.versions.is_some() {
            self.keep(before, Why::Agent);
        }
    }

    /// Ukur ulang, tata isi kotak, lalu jadikan satu langkah undo.
    fn agent_settle(&mut self, ctx: &Context) {
        let ed = &mut self.editor;
        ed.fit_texts(ctx);
        ed.settle(&[]);
        ed.refresh_scene(ctx);
        ed.commit();
    }

    fn agent_undo(&mut self, ctx: &Context) -> Result<(), String> {
        self.agent_settle(ctx);
        let now = self.editor.revision();
        let Some((_, steps)) = self.agents.streak.filter(|s| s.0 == now && s.1 > 0) else {
            return Err("There is nothing of yours to undo: either you changed nothing, or the person has changed or saved the diagram since.".into());
        };
        self.editor.step_history(true);
        self.agents.streak = Some((self.editor.revision(), steps - 1));
        self.editor.refresh_scene(ctx);
        self.write_recovery();
        Ok(())
    }

    /// Keterangan singkat untuk halaman pengaturan.
    pub fn agent_status(&self) -> String {
        match (&self.agents.problem, self.agents.last) {
            (Some(why), _) => trf("Could not open the connection: {}", &[why]),
            (None, None) => tr("Ready. No agent has connected yet.").into(),
            (None, Some(at)) => match at.elapsed().as_secs() / 60 {
                0 => tr("An agent used Coretan just now.").into(),
                m => trf("An agent last used Coretan {} min ago.", &[&m]),
            },
        }
    }
}

fn json_part(v: Value) -> Vec<Value> {
    vec![text_part(v.to_string())]
}
