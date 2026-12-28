//! Mesin simulasi kejadian diskrit: tiap request jalan sendiri dari komponen ke komponen.
//! Pemanggil menunggu yang dipanggilnya sambil tetap memegang slotnya, jadi kemacetan di belakang
//! merambat ke depan seperti di sistem sungguhan. Queue memutus rantai itu.
//! Client yang nggak sabar pergi duluan, tapi pekerjaan yang ditinggalkannya tetap diselesaikan.
use super::meter::{Meter, Stats};
use super::{Id, Network, Role, Sim};
use std::cmp::Ordering;
use std::collections::{BinaryHeap, HashMap, VecDeque};

/// Batas kejadian per panggilan, supaya antarmukanya nggak ikut macet.
const BUDGET: usize = 150_000;
/// Panggilan bertumpuk paling dalam.
const DEEPEST: usize = 24;

struct Event {
    at: f64,
    /// Urutan dibuatnya, supaya kejadian di waktu yang sama selalu berurutan sama.
    order: u64,
    what: What,
}

enum What {
    /// Request baru dari luar.
    Arrive,
    /// Pekerjaan sendiri `Job` ini selesai.
    Go(usize),
    /// Client berhenti menunggu, kalau stempelnya masih sama.
    GiveUp(usize, u64),
    /// Client mencoba lagi.
    Again { node: usize, born: f64, tries: u32 },
}

impl Ord for Event {
    fn cmp(&self, o: &Self) -> Ordering {
        // Terbalik: `BinaryHeap` mengeluarkan yang terbesar, yang dicari yang paling awal.
        o.at.total_cmp(&self.at).then(o.order.cmp(&self.order))
    }
}
impl PartialOrd for Event {
    fn partial_cmp(&self, o: &Self) -> Option<Ordering> {
        Some(self.cmp(o))
    }
}
impl PartialEq for Event {
    fn eq(&self, o: &Self) -> bool {
        self.cmp(o).is_eq()
    }
}
impl Eq for Event {}

/// Satu request yang lagi ditangani satu komponen.
struct Job {
    node: usize,
    parent: Option<usize>,
    /// Garis yang dilewatinya untuk sampai ke sini.
    line: Option<usize>,
    /// Dari client: sudah berapa kali dicoba sebelumnya.
    root: Option<u32>,
    /// Pembeda dari request lain yang pernah memakai tempat yang sama. 0 = sudah selesai atau ditinggal.
    stamp: u64,
    depth: usize,
    born: f64,
    /// Garis yang masih harus dipanggil.
    plan: Vec<usize>,
    step: usize,
    /// Lagi memegang slot.
    holds: bool,
    /// Lagi diteruskan; tujuannya baru dipilih sesudahnya.
    passing: bool,
    failed: bool,
    rejected: bool,
    /// Datanya ketemu di cache.
    hit: bool,
}

struct Node {
    id: Id,
    sim: Sim,
    out: Vec<usize>,
    /// Queue yang mengirim ke sini.
    feeders: Vec<usize>,
    busy: u32,
    waiting: VecDeque<usize>,
    /// Isi queue.
    backlog: u32,
    pumping: bool,
    turn: usize,
    tokens: f64,
    tokens_at: f64,
    busy_at: f64,
    meter: Meter,
}

impl Node {
    fn slots(&self) -> u32 {
        self.sim.alive() * if self.sim.role.passes() { 1 } else { self.sim.slots.max(1) }
    }

    fn touch(&mut self, now: f64) {
        self.meter.busy(now, self.busy as f64 * (now - self.busy_at));
        self.busy_at = now;
    }

    fn accepts(&self) -> bool {
        self.sim.role == Role::Client || self.busy < self.slots()
    }

    fn alive(&self) -> bool {
        self.sim.alive() > 0
    }

    /// Yang boleh menunggu di depan pintu. Untuk yang cuma meneruskan: sepersepuluh detik kerjanya.
    fn room(&self) -> usize {
        match self.sim.role.passes() {
            true => (self.slots() as f32 * self.sim.pace / 10.0).max(1.0) as usize,
            false => self.sim.room as usize,
        }
    }
}

struct Line {
    id: Id,
    to: Vec<usize>,
    turn: usize,
    meter: Meter,
}

/// Keadaan satu komponen, untuk ditampilkan.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct NodeState {
    pub sim: Sim,
    pub stats: Stats,
    /// Bagian kapasitas yang terpakai, 0..1.
    pub busy: f32,
    pub waiting: u32,
    /// Masih ada yang menunggu giliran, di sini atau di queue yang mengisinya.
    behind: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Level {
    Fine,
    Busy,
    Full,
}

impl NodeState {
    /// Nggak ada satu pun salinannya yang jalan.
    pub fn dead(&self) -> bool {
        self.sim.role != Role::Client && self.sim.alive() == 0
    }

    /// Seberapa penuh, 0..1. `None` untuk yang nggak punya batas.
    pub fn fullness(&self) -> Option<f32> {
        match self.sim.role {
            Role::Client => None,
            Role::Queue => Some((self.waiting as f32 / self.sim.room.max(1) as f32).clamp(self.busy, 1.0)),
            _ => Some(self.busy),
        }
    }

    pub fn level(&self) -> Level {
        let turned_away = self.sim.role != Role::Client && self.stats.fail_share() > 0.01;
        let queue = self.sim.role == Role::Queue;
        let filling = self.waiting as f32 / self.sim.room.max(1) as f32;
        if turned_away || self.busy > 0.97 && self.behind || queue && filling > 0.5 {
            Level::Full
        } else if self.busy > 0.7 || queue && filling > 0.05 {
            Level::Busy
        } else {
            Level::Fine
        }
    }
}

struct Rng(u64);

impl Rng {
    /// 0..1, nggak pernah persis nol.
    fn unit(&mut self) -> f64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        ((self.0 >> 11) as f64 + 1.0) / (1u64 << 53) as f64
    }
}

pub struct Engine {
    pub now: f64,
    /// Request per detik dari semua client.
    pub load: f32,
    net: Network,
    sources: Vec<usize>,
    nodes: Vec<Node>,
    lines: Vec<Line>,
    events: BinaryHeap<Event>,
    order: u64,
    jobs: Vec<Job>,
    free: Vec<usize>,
    total: Meter,
    /// Pesan dari queue yang gagal dikerjakan.
    lost: Meter,
    rng: Rng,
}

impl Engine {
    pub fn new(net: Network, load: f32) -> Self {
        let lines: Vec<Line> = net
            .links
            .iter()
            .map(|l| Line { id: l.id, to: l.to.clone(), turn: 0, meter: Meter::default() })
            .collect();
        let role = |i: usize| net.nodes[i].1.role;
        let nodes = net.nodes.iter().enumerate().map(|(i, (id, sim))| {
            let mut out: Vec<usize> = (0..lines.len()).filter(|l| net.links[*l].from == i).collect();
            // Cache ditanya duluan, dan menaruh ke queue paling akhir.
            out.sort_by_key(|l| match role(net.links[*l].to[0]) {
                Role::Cache => 0,
                Role::Queue => 2,
                _ => 1,
            });
            let feeds = |l: &&super::Link| l.to.contains(&i) && role(l.from) == Role::Queue;
            Node {
                id: *id,
                sim: *sim,
                out,
                feeders: net.links.iter().filter(feeds).map(|l| l.from).collect(),
                busy: 0,
                waiting: VecDeque::new(),
                backlog: 0,
                pumping: false,
                turn: 0,
                tokens: 0.0,
                tokens_at: 0.0,
                busy_at: 0.0,
                meter: Meter::default(),
            }
        });
        let nodes = nodes.collect();
        let mut made = Self {
            now: 0.0,
            load,
            sources: net.sources(),
            net,
            nodes,
            lines,
            events: BinaryHeap::new(),
            order: 0,
            jobs: vec![],
            free: vec![],
            total: Meter::default(),
            lost: Meter::default(),
            rng: Rng(0x9E37_79B9_7F4A_7C15),
        };
        made.next_arrival();
        made
    }

    /// Diagramnya diubah selagi jalan. Yang cuma ganti angka dilanjutkan; selain itu mulai lagi.
    /// `true` kalau ada yang berubah.
    pub fn follow(&mut self, net: Network) -> bool {
        if net == self.net {
            return false;
        }
        if !net.same_shape(&self.net) {
            *self = Self::new(net, self.load);
            return true;
        }
        for (node, (_, sim)) in self.nodes.iter_mut().zip(&net.nodes) {
            node.sim = *sim;
        }
        self.net = net;
        // Yang antre di komponen yang mati nggak bakal dilayani.
        for i in 0..self.nodes.len() {
            while !self.nodes[i].alive()
                && let Some(j) = self.nodes[i].waiting.pop_front()
            {
                self.reject(j);
            }
        }
        (0..self.nodes.len()).for_each(|i| self.refill(i));
        true
    }

    pub fn has_sources(&self) -> bool {
        !self.sources.is_empty()
    }

    /// Jalankan `seconds` detik waktu simulasi.
    pub fn advance(&mut self, seconds: f64) {
        let end = self.now + seconds;
        for _ in 0..BUDGET {
            let Some(e) = self.events.peek().filter(|e| e.at <= end) else {
                self.now = end;
                break;
            };
            self.now = e.at;
            match self.events.pop().unwrap().what {
                What::Go(j) if self.jobs[j].passing => self.pass(j),
                What::Go(j) => self.proceed(j),
                What::Arrive => {
                    self.arrive();
                    self.next_arrival();
                }
                What::GiveUp(j, stamp) if self.jobs[j].stamp == stamp => {
                    self.jobs[j].stamp = 0;
                    self.settle(j, false);
                }
                What::GiveUp(..) => {}
                What::Again { node, born, tries } => self.request(node, born, tries),
            }
        }
        let now = self.now;
        self.nodes.iter_mut().for_each(|n| n.touch(now));
    }

    fn schedule(&mut self, after: f64, what: What) {
        self.order += 1;
        self.events.push(Event { at: self.now + after, order: self.order, what });
    }

    fn next_arrival(&mut self) {
        if !self.sources.is_empty() {
            let gap = -self.rng.unit().ln() / self.load.max(0.1) as f64;
            // Dibatasi supaya beban yang tiba-tiba dinaikkan cepat terasa.
            self.schedule(gap.min(1.0), What::Arrive);
        }
    }

    fn arrive(&mut self) {
        let weight = |i: usize| match self.nodes[i].sim {
            Sim { role: Role::Client, rate, .. } => rate.max(0.0) as f64,
            _ => 1.0,
        };
        let sum: f64 = self.sources.iter().map(|i| weight(*i)).sum();
        let mut pick = self.rng.unit() * sum;
        let found = self.sources.iter().find(|i| {
            pick -= weight(**i);
            pick <= 0.0
        });
        if let Some(i) = found.copied().filter(|_| sum > 0.0) {
            self.request(i, self.now, 0);
        }
    }

    /// Client mengirim satu request, atau mencobanya lagi.
    fn request(&mut self, node: usize, born: f64, tries: u32) {
        let j = self.place(node, None, None, 0);
        let stamp = self.order + 1;
        let n = &mut self.nodes[node];
        let job = &mut self.jobs[j];
        (job.root, job.born, job.stamp) = (Some(tries), born, stamp);
        // Client nggak tahu mana yang mati; dia cuma bergiliran.
        if !n.out.is_empty() {
            job.plan = vec![n.out[n.turn % n.out.len()]];
            n.turn += 1;
        }
        let patience = n.sim.patience.max(0.01) as f64;
        self.schedule(patience, What::GiveUp(j, stamp));
        self.proceed(j);
    }

    /// Hasil akhir untuk client, atau dicoba lagi dengan jeda yang makin panjang.
    fn settle(&mut self, j: usize, ok: bool) {
        let Job { node, born, root: Some(tries), .. } = self.jobs[j] else { return };
        if !ok && tries < self.nodes[node].sim.retries {
            let pause = 0.1 * 2f64.powi(tries.min(6) as i32) * (0.5 + self.rng.unit());
            return self.schedule(pause, What::Again { node, born, tries: tries + 1 });
        }
        let (now, ms) = (self.now, (self.now - born) * 1000.0);
        self.nodes[node].meter.add(now, ms, ok);
        self.total.add(now, ms, ok);
    }

    fn place(&mut self, node: usize, parent: Option<usize>, line: Option<usize>, depth: usize) -> usize {
        let job = Job {
            node,
            parent,
            line,
            root: None,
            stamp: 0,
            depth,
            born: self.now,
            plan: vec![],
            step: 0,
            holds: false,
            passing: false,
            failed: false,
            rejected: false,
            hit: false,
        };
        match self.free.pop() {
            Some(j) => {
                self.jobs[j] = job;
                j
            }
            None => {
                self.jobs.push(job);
                self.jobs.len() - 1
            }
        }
    }

    fn send(&mut self, node: usize, parent: Option<usize>, line: Option<usize>, depth: usize) {
        let j = self.place(node, parent, line, depth);
        let n = &mut self.nodes[node];
        match n.sim.role {
            Role::Client => {
                if !n.out.is_empty() {
                    self.jobs[j].plan = vec![n.out[n.turn % n.out.len()]];
                    n.turn += 1;
                }
                self.proceed(j);
            }
            _ if !n.alive() => self.reject(j),
            Role::Queue if n.backlog >= n.sim.room => self.reject(j),
            _ if n.busy < n.slots() => self.start(j),
            _ if n.waiting.len() < n.room() => n.waiting.push_back(j),
            _ => self.reject(j),
        }
    }

    /// Selesai diteruskan: lepaskan tempatnya, lalu tentukan ke mana perginya.
    fn pass(&mut self, j: usize) {
        let i = self.jobs[j].node;
        let now = self.now;
        (self.jobs[j].passing, self.jobs[j].holds) = (false, false);
        let n = &mut self.nodes[i];
        n.touch(now);
        n.busy -= 1;
        match n.sim.role {
            Role::Limiter => {
                let rate = n.sim.rate.max(0.1) as f64;
                // Kelonggaran sepersepuluh detik, supaya datang yang nggak rata tetap lolos.
                n.tokens = (n.tokens + (now - n.tokens_at) * rate).min((rate / 10.0).max(1.0));
                n.tokens_at = now;
                if n.tokens >= 1.0 {
                    n.tokens -= 1.0;
                    self.jobs[j].plan = n.out.clone();
                    self.proceed(j);
                } else {
                    self.reject(j);
                }
            }
            Role::Queue if n.backlog < n.sim.room => {
                n.backlog += 1;
                // Pengirimnya langsung lanjut; isinya dikerjakan belakangan.
                self.finish(j);
                self.pump(i, 0);
            }
            Role::Queue => self.reject(j),
            _ => {
                // Health check: tujuan yang mati dilewati, selama masih ada yang hidup.
                let (len, turn) = (n.out.len(), n.turn);
                let spot = |k: &usize| {
                    let line = &self.lines[self.nodes[i].out[(turn + k) % len]];
                    line.to.iter().any(|t| self.nodes[*t].alive())
                };
                if len > 0 {
                    let turn = turn + (0..len).find(spot).unwrap_or(0);
                    let n = &mut self.nodes[i];
                    self.jobs[j].plan = vec![n.out[turn % len]];
                    n.turn = turn + 1;
                }
                self.proceed(j);
            }
        }
        self.refill(i);
    }

    fn reject(&mut self, j: usize) {
        (self.jobs[j].failed, self.jobs[j].rejected) = (true, true);
        self.finish(j);
    }

    /// Dapat slot: kerjakan bagiannya sendiri, sambil menentukan siapa yang dipanggil setelahnya.
    fn start(&mut self, j: usize) {
        let i = self.jobs[j].node;
        let now = self.now;
        let hit = self.nodes[i].sim.role.caches() && self.rng.unit() < self.nodes[i].sim.hit as f64;
        let n = &mut self.nodes[i];
        n.touch(now);
        n.busy += 1;
        let job = &mut self.jobs[j];
        if n.sim.role.passes() {
            (job.holds, job.passing) = (true, true);
            let seconds = 1.0 / n.sim.pace.max(0.1) as f64;
            return self.schedule(seconds, What::Go(j));
        }
        (job.holds, job.hit) = (true, hit);
        job.plan = if hit { vec![] } else { n.out.clone() };
        // Kebanyakan dekat rata-rata, sesekali jauh lebih lama.
        let ms = n.sim.ms as f64 * -(self.rng.unit() * self.rng.unit()).ln() / 2.0;
        self.schedule(ms / 1000.0, What::Go(j));
    }

    /// Lanjut ke panggilan berikutnya, atau selesai kalau sudah habis.
    fn proceed(&mut self, j: usize) {
        loop {
            let job = &mut self.jobs[j];
            let next = job.plan.get(job.step).copied().filter(|_| !job.failed);
            let Some(l) = next else { return self.finish(j) };
            job.step += 1;
            let (hit, depth) = (job.hit, job.depth);
            let line = &self.lines[l];
            // Yang mati dilewati, selama masih ada penggantinya.
            let n = line.to.len();
            let spot = |k: &usize| self.nodes[line.to[(line.turn + k) % n]].alive();
            let turn = line.turn + (0..n).find(spot).unwrap_or(0);
            let to = line.to[turn % n];
            // Sudah ketemu di cache, jadi database-nya nggak perlu ditanya.
            let known = hit && self.nodes[to].sim.role == Role::Database;
            if known || depth >= DEEPEST || self.is_caller(j, to) {
                continue;
            }
            self.lines[l].turn = turn + 1;
            return self.send(to, Some(j), Some(l), depth + 1);
        }
    }

    /// `node` lagi menunggu `j`. Panah balik di diagram bukan berarti dipanggil lagi.
    fn is_caller(&self, j: usize, node: usize) -> bool {
        let mut at = Some(j);
        while let Some(j) = at {
            if self.jobs[j].node == node {
                return true;
            }
            at = self.jobs[j].parent;
        }
        false
    }

    fn finish(&mut self, j: usize) {
        let Job { node, parent, line, root, stamp, holds, failed, rejected, hit, born, .. } = self.jobs[j];
        self.free.push(j);
        self.jobs[j].stamp = 0;
        if root.is_some() {
            // Tanpa stempel berarti client-nya sudah keburu pergi.
            if stamp != 0 {
                self.settle(j, !failed);
            }
            return;
        }
        let (now, ms) = (self.now, (self.now - born) * 1000.0);
        let n = &mut self.nodes[node];
        // Komponen cuma disalahkan untuk yang ditolaknya sendiri; client merasakan semuanya.
        let ok = if n.sim.role == Role::Client { !failed } else { !rejected };
        n.meter.add(now, ms, ok);
        // Cache yang gagal dianggap nggak ketemu: pemanggilnya lanjut bertanya ke database.
        let harmless = n.sim.role == Role::Cache && n.out.is_empty();
        if let Some(l) = line {
            self.lines[l].meter.add(now, ms, !failed);
        }
        if holds {
            n.touch(now);
            n.busy -= 1;
            self.refill(node);
        }
        match parent {
            Some(p) => {
                self.jobs[p].failed |= failed && !harmless;
                self.jobs[p].hit |= hit && self.nodes[node].sim.role == Role::Cache;
                self.proceed(p);
            }
            None => self.lost.add(now, ms, !failed),
        }
    }

    /// Isi slot yang kosong, dari yang antre dulu, baru dari queue.
    fn refill(&mut self, i: usize) {
        while self.nodes[i].accepts() {
            let Some(j) = self.nodes[i].waiting.pop_front() else { break };
            self.start(j);
        }
        for q in self.nodes[i].feeders.clone() {
            self.pump(q, 0);
        }
    }

    /// Serahkan isi queue `q` ke penerima yang masih punya tempat.
    fn pump(&mut self, q: usize, depth: usize) {
        // Dua queue yang saling mengisi jangan sampai berputar selamanya di satu saat.
        if self.nodes[q].pumping || !self.nodes[q].alive() || depth >= DEEPEST {
            return;
        }
        self.nodes[q].pumping = true;
        for _ in 0..self.nodes[q].backlog {
            let out = &self.nodes[q].out;
            let (n, turn) = (out.len(), self.nodes[q].turn);
            let spot = (0..n).map(|k| out[(turn + k) % n]).find_map(|l| {
                let line = &self.lines[l];
                let to = (0..line.to.len()).map(|k| line.to[(line.turn + k) % line.to.len()]);
                Some((l, to.into_iter().find(|t| self.nodes[*t].accepts())?))
            });
            let Some((l, to)) = spot else { break };
            self.nodes[q].turn += 1;
            self.lines[l].turn += 1;
            self.nodes[q].backlog -= 1;
            self.send(to, None, Some(l), depth + 1);
        }
        self.nodes[q].pumping = false;
    }

    // ---- hasil ----

    pub fn total(&self) -> Stats {
        self.total.stats(self.now)
    }

    /// Pesan dari queue yang hilang per detik.
    pub fn lost(&self) -> f32 {
        self.lost.stats(self.now).failed
    }

    pub fn nodes(&self) -> impl Iterator<Item = (Id, NodeState)> {
        self.nodes.iter().map(|n| {
            let stats = n.meter.stats(self.now);
            let has_limit = n.sim.role != Role::Client && n.alive();
            let busy = if has_limit { (stats.slots / n.slots() as f32).min(1.0) } else { 0.0 };
            let waiting = n.waiting.len() as u32 + n.backlog;
            let behind = waiting > 0 || n.feeders.iter().any(|q| self.nodes[*q].backlog > 0);
            (n.id, NodeState { sim: n.sim, stats, busy, waiting, behind })
        })
    }

    /// Lalu lintas tiap konektor.
    pub fn lines(&self) -> HashMap<Id, Stats> {
        let mut out: HashMap<Id, Stats> = HashMap::new();
        for l in &self.lines {
            let (s, sum) = (l.meter.stats(self.now), out.entry(l.id).or_default());
            sum.done += s.done;
            sum.failed += s.failed;
            sum.p99 = sum.p99.max(s.p99);
        }
        out
    }

    /// Banyak yang gagal, padahal nggak ada yang penuh: jawabannya datang setelah client menyerah.
    /// Yang paling sibuk biasanya yang paling lama.
    pub fn too_slow(&self) -> Option<Id> {
        if self.culprit().is_some() || self.total().fail_share() <= 0.01 {
            return None;
        }
        let busiest = self.nodes().filter(|n| n.1.sim.role != Role::Client);
        busiest.max_by(|a, b| a.1.busy.total_cmp(&b.1.busy)).map(|n| n.0)
    }

    /// Komponen yang menahan semuanya: penuh, padahal yang dipanggilnya masih longgar.
    pub fn culprit(&self) -> Option<Id> {
        let states: Vec<NodeState> = self.nodes().map(|n| n.1).collect();
        let full = |i: usize| states[i].level() == Level::Full;
        let calls = |i: usize| self.nodes[i].out.iter().flat_map(|l| self.lines[*l].to.iter().copied());
        let blamed = |i: &usize| full(*i) && !calls(*i).any(|t| t != *i && full(t));
        let worst = (0..states.len()).filter(blamed).max_by_key(|i| states[*i].waiting);
        // Dua yang penuh dan saling memanggil: tunjuk saja yang antreannya paling panjang.
        let worst =
            worst.or_else(|| (0..states.len()).filter(|i| full(*i)).max_by_key(|i| states[*i].waiting));
        worst.map(|i| self.nodes[i].id)
    }
}
