// SPDX-License-Identifier: GPL-3.0-only
//! Firefly: an independent nocturnal generative ecosystem.
use std::{env, io::{self, Write}, time::{Duration, Instant}};
use std::f64::consts::TAU;
use crossterm::{cursor, event::{self, Event, KeyCode, KeyEventKind}, execute, queue,
    style::{Color, Print, SetForegroundColor, ResetColor}, terminal};

#[derive(Clone, Copy)]
struct Vec2 { x: f64, y: f64 }
impl Vec2 {
    fn new(x: f64, y: f64) -> Self { Self { x, y } }
    fn length(self) -> f64 { self.x.hypot(self.y) }
    fn scale(self, k: f64) -> Self { Self::new(self.x*k, self.y*k) }
    fn add(self, b: Self) -> Self { Self::new(self.x+b.x,self.y+b.y) }
    fn limit(self, max: f64) -> Self {
        let n = self.length();
        if n > max { self.scale(max/n) } else { self }
    }
}
struct Rng(u64);
impl Rng {
    fn next(&mut self) -> f64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 11) as f64 / (1u64 << 53) as f64
    }
    fn range(&mut self, a: f64, b: f64) -> f64 { a+(b-a)*self.next() }
}
#[derive(Clone)]
struct Agent {
    position: Vec2,
    velocity: Vec2,
    phase: f64,
    frequency: f64,
    age: f64,
    lifetime: f64,
}
impl Agent {
    fn spawn(rng: &mut Rng) -> Self {
        Self {
            position: Vec2::new(rng.next(),rng.next()),
            velocity: Vec2::new(rng.range(-0.02,0.02),rng.range(-0.02,0.02)),
            phase: rng.range(0.0,TAU),
            frequency: rng.range(1.0,2.4),
            age: 0.0,
            lifetime: rng.range(40.0,150.0),
        }
    }
    fn light(&self) -> f64 {
        let pulse = (0.5+0.5*self.phase.cos()).powi(5);
        let fade = (self.age/2.0).min(1.0).min(((self.lifetime-self.age)/3.0).clamp(0.0,1.0));
        (0.04+0.96*pulse)*fade
    }
}
struct World {
    agents: Vec<Agent>,
    rng: Rng,
    time: f64,
    coupling: f64,
    wind: f64,
    attract: bool,
    births: u64,
}
fn wrapped_delta(a: f64,b: f64) -> f64 { (b-a+0.5).rem_euclid(1.0)-0.5 }
impl World {
    fn new(count: usize, seed: u64) -> Self {
        let mut rng = Rng(seed.max(1));
        let agents = (0..count).map(|_| Agent::spawn(&mut rng)).collect();
        Self { agents,rng,time:0.0,coupling:1.6,wind:0.4,attract:true,births:0 }
    }
    fn coherence(&self) -> (f64,f64) {
        let n = self.agents.len().max(1) as f64;
        let x = self.agents.iter().map(|a| a.phase.cos()).sum::<f64>()/n;
        let y = self.agents.iter().map(|a| a.phase.sin()).sum::<f64>()/n;
        (x.hypot(y),y.atan2(x))
    }
    fn step(&mut self, dt: f64) {
        self.time += dt;
        let (order,mean) = self.coherence();
        // A spatial grid bounds neighbor searches to nearby cells.
        const SIDE: usize = 16;
        let mut grid = vec![Vec::<usize>::new(); SIDE*SIDE];
        let old = self.agents.clone();
        for (i,a) in old.iter().enumerate() {
            let x = (a.position.x*SIDE as f64) as usize % SIDE;
            let y = (a.position.y*SIDE as f64) as usize % SIDE;
            grid[y*SIDE+x].push(i);
        }
        for (i,a) in self.agents.iter_mut().enumerate() {
            let gx = (a.position.x*SIDE as f64) as usize % SIDE;
            let gy = (a.position.y*SIDE as f64) as usize % SIDE;
            let mut force = Vec2::new(0.0,0.0);
            let mut local = 0.0;
            let mut neighbors = 0.0;
            for dy in [-1isize,0,1] {
                for dx in [-1isize,0,1] {
                    let x = (gx as isize+dx).rem_euclid(SIDE as isize) as usize;
                    let y = (gy as isize+dy).rem_euclid(SIDE as isize) as usize;
                    for &j in &grid[y*SIDE+x] {
                        if i == j { continue; }
                        let b = &old[j];
                        let delta = Vec2::new(wrapped_delta(a.position.x,b.position.x),wrapped_delta(a.position.y,b.position.y));
                        let distance = delta.length();
                        if distance > 0.06 || distance < 1e-8 { continue; }
                        let strength = if distance < 0.012 { -0.003 } else { 0.001 };
                        force = force.add(delta.scale(strength/distance));
                        force = force.add(b.velocity.add(a.velocity.scale(-1.0)).scale(0.015));
                        local += (b.phase-a.phase).sin();
                        neighbors += 1.0;
                    }
                }
            }
            if neighbors > 0.0 { force = force.scale(1.0/neighbors); local /= neighbors; }
            let t = self.time;
            let breeze = Vec2::new((t*0.17+a.position.y*TAU).sin(),(t*0.13+a.position.x*TAU).cos()).scale(self.wind*0.012);
            force = force.add(breeze).add(Vec2::new(self.rng.range(-0.02,0.02),self.rng.range(-0.02,0.02)));
            if self.attract {
                let target = Vec2::new(0.5+0.23*(t*0.09).cos(),0.5+0.23*(t*0.07).sin());
                force = force.add(Vec2::new(wrapped_delta(a.position.x,target.x),wrapped_delta(a.position.y,target.y)).scale(0.018));
            }
            a.velocity = a.velocity.scale((-dt*0.4).exp()).add(force.scale(dt)).limit(0.09);
            a.position = a.position.add(a.velocity.scale(dt));
            a.position.x = a.position.x.rem_euclid(1.0);
            a.position.y = a.position.y.rem_euclid(1.0);
            a.phase = (a.phase+dt*(a.frequency+self.coupling*(0.6*local+0.4*order*(mean-a.phase).sin()))).rem_euclid(TAU);
            a.age += dt;
            if a.age >= a.lifetime { *a = Agent::spawn(&mut self.rng); self.births += 1; }
        }
    }
}
const PALETTES: [(&str, [u8;3]);5] = [("forest",[150,255,170]),("lunar",[170,205,255]),("amber",[255,195,95]),("ocean",[80,230,240]),("aurora",[220,150,255])];
const DOTS: [[u8;2];4] = [[1,8],[2,16],[4,32],[64,128]];
#[derive(Clone,Copy,Default)]
struct Cell { dots: u8, light: f64 }
struct Canvas { width: usize, height: usize, cells: Vec<Cell> }
impl Canvas {
    fn new(w: usize,h: usize) -> Self { Self { width:w,height:h,cells:vec![Cell::default();w*h] } }
    fn dot(&mut self,x: i32,y: i32,light: f64) {
        if x<0 || y<0 || x>= (self.width*2) as i32 || y >= (self.height*4) as i32 || light<0.035 { return; }
        let (x,y) = (x as usize,y as usize);
        let c = &mut self.cells[(y/4)*self.width+x/2];
        c.dots |= DOTS[y%4][x%2];
        c.light = c.light.max(light);
    }
    fn paint(&mut self,world: &World) {
        for a in &world.agents {
            let x = (a.position.x*(self.width*2) as f64) as i32;
            let y = (a.position.y*(self.height*4) as f64) as i32;
            let l = a.light();
            self.dot(x,y,l);
            if l>0.45 {
                for (dx,dy) in [(-1,0),(1,0),(0,-1),(0,1)] { self.dot(x+dx,y+dy,l*0.32); }
            }
        }
    }
}
struct Config { population: usize, fps: u64, seed: u64, palette: usize, frames: Option<u64> }
impl Config {
    fn parse() -> Result<Option<Self>,String> {
        let mut c = Self { population:240,fps:30,seed:42,palette:0,frames:None };
        let mut args = env::args().skip(1);
        while let Some(arg) = args.next() {
            if arg=="--help" || arg=="-h" {
                println!("Firefly 1.0\n--population 1..2000 --fps 1..60 --seed N --palette forest|lunar|amber|ocean|aurora --frames N (headless simulation)");
                return Ok(None);
            }
            let value = args.next().ok_or_else(|| format!("missing value for {arg}"))?;
            match arg.as_str() {
                "--population" => c.population=value.parse().map_err(|_| "invalid population")?,
                "--fps" => c.fps=value.parse().map_err(|_| "invalid fps")?,
                "--seed" => c.seed=value.parse().map_err(|_| "invalid seed")?,
                "--frames" => c.frames=Some(value.parse().map_err(|_| "invalid frames")?),
                "--palette" => c.palette=PALETTES.iter().position(|p| p.0==value).ok_or("unknown palette")?,
                _ => return Err(format!("unknown argument {arg}")),
            }
        }
        if !(1..=2000).contains(&c.population) || !(1..=60).contains(&c.fps) || c.frames.is_some_and(|n| n>100000) { return Err("population, fps or frames outside limits".into()); }
        Ok(Some(c))
    }
}
// Restore the terminal even when rendering or input returns an error.
struct TerminalGuard;
impl TerminalGuard {
    fn enter() -> io::Result<Self> {
        terminal::enable_raw_mode()?;
        let guard = Self;
        execute!(io::stdout(),terminal::EnterAlternateScreen,cursor::Hide)?;
        Ok(guard)
    }
}
impl Drop for TerminalGuard {
    fn drop(&mut self) {
        let _ = execute!(io::stdout(),ResetColor,cursor::Show,terminal::LeaveAlternateScreen);
        let _ = terminal::disable_raw_mode();
    }
}
fn render(out: &mut impl Write,world: &World,palette: usize,paused: bool) -> io::Result<()> {
    let (w,h) = terminal::size()?;
    queue!(out,cursor::MoveTo(0,0),terminal::Clear(terminal::ClearType::All))?;
    if w<45 || h<10 { queue!(out,Print("Resize terminal to at least 45 x 10"))?; return out.flush(); }
    let width = (w as usize-1).min(300);
    let height = (h as usize-6).min(150);
    let mut canvas = Canvas::new(width,height);
    canvas.paint(world);
    let (name,rgb) = PALETTES[palette];
    queue!(out,SetForegroundColor(Color::Rgb{r:rgb[0],g:rgb[1],b:rgb[2]}),Print("F I R E F L Y  /  NOCTURNAL ECOSYSTEM"))?;
    for y in 0..height {
        queue!(out,cursor::MoveTo(0,(y+2) as u16))?;
        let mut last = 255u8;
        for x in 0..width {
            let c = canvas.cells[y*width+x];
            if c.dots==0 { queue!(out,Print(' '))?; continue; }
            let level = (c.light.clamp(0.0,1.0)*15.0).ceil() as u8;
            if level!=last {
                let shade = |v:u8| (v as f64*(0.15+0.85*level as f64/15.0)) as u8;
                queue!(out,SetForegroundColor(Color::Rgb{r:shade(rgb[0]),g:shade(rgb[1]),b:shade(rgb[2])}))?;
                last=level;
            }
            queue!(out,Print(char::from_u32(0x2800+c.dots as u32).unwrap_or(' ')))?;
        }
    }
    let (order,_) = world.coherence();
    let meter = "━".repeat((order.clamp(0.0,1.0)*12.0).round() as usize);
    queue!(out,ResetColor,cursor::MoveTo(0,(height+2) as u16),Print(format!("N {}  Sync {:5.1}%  {}",world.agents.len(),order*100.0,meter)),
        cursor::MoveTo(0,(height+3) as u16),Print(format!("{} | K {:.1} | births {}{}",name,world.coupling,world.births,if paused {" | PAUSED"} else {""})),
        cursor::MoveTo(0,(height+4) as u16),Print("Q quit  Space pause  P palette  +/- coupling"))?;
    if width>=60 { queue!(out,cursor::MoveTo(0,(height+5) as u16),Print("A attractor  W wind  R reset"))?; }
    out.flush()
}
fn run(c: Config) -> io::Result<()> {
    let mut world = World::new(c.population,c.seed);
    let dt = 1.0/c.fps as f64;
    if let Some(frames) = c.frames {
        for _ in 0..frames { world.step(dt); }
        println!("population={} coherence={:.6} births={} time={:.3}",world.agents.len(),world.coherence().0,world.births,world.time);
        return Ok(());
    }
    let _guard = TerminalGuard::enter()?;
    let mut out = io::BufWriter::new(io::stdout().lock());
    let mut palette = c.palette;
    let mut paused = false;
    let period = Duration::from_secs_f64(dt);
    loop {
        let start = Instant::now();
        if !paused { world.step(dt); }
        render(&mut out,&world,palette,paused)?;
        while event::poll(period.saturating_sub(start.elapsed()))? {
            if let Event::Key(k) = event::read()? {
                if k.kind==KeyEventKind::Release { continue; }
                match k.code {
                    KeyCode::Esc | KeyCode::Char('q') => return Ok(()),
                    KeyCode::Char('c') if k.modifiers.contains(event::KeyModifiers::CONTROL) => return Ok(()),
                    KeyCode::Char(' ') => paused = !paused,
                    KeyCode::Char('p') => palette=(palette+1)%PALETTES.len(),
                    KeyCode::Char('+') | KeyCode::Char('=') => world.coupling=(world.coupling+0.2).min(8.0),
                    KeyCode::Char('-') => world.coupling=(world.coupling-0.2).max(0.0),
                    KeyCode::Char('a') => world.attract = !world.attract,
                    KeyCode::Char('w') => world.wind=if world.wind>0.0 {0.0} else {0.4},
                    KeyCode::Char('r') => world=World::new(c.population,c.seed),
                    _ => {}
                }
            }
            if start.elapsed()>=period { break; }
        }
    }
}
fn main() {
    let result = Config::parse().and_then(|c| match c { Some(c)=>run(c).map_err(|e|e.to_string()),None=>Ok(()) });
    if let Err(e)=result { eprintln!("firefly: {e}"); std::process::exit(1); }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn deterministic() { let mut a=World::new(20,42); let mut b=World::new(20,42); for _ in 0..100 {a.step(0.03);b.step(0.03);} assert_eq!(a.agents[0].position.x,b.agents[0].position.x); }
    #[test] fn bounded_positions() { let mut w=World::new(50,9); for _ in 0..200 {w.step(0.05);} assert!(w.agents.iter().all(|a|(0.0..1.0).contains(&a.position.x)&&(0.0..1.0).contains(&a.position.y))); }
    #[test] fn synchronized() { let mut w=World::new(10,1); for a in &mut w.agents {a.phase=1.0;} assert!((w.coherence().0-1.0).abs()<1e-10); }
    #[test] fn wrap() { assert!((wrapped_delta(0.95,0.05)-0.1).abs()<1e-10); }
    #[test] fn braille() { let mut c=Canvas::new(1,1); for y in 0..4 {for x in 0..2 {c.dot(x,y,1.0);}} assert_eq!(c.cells[0].dots,255); }
    #[test] fn rebirth() {let mut w=World::new(1,2); w.agents[0].age=w.agents[0].lifetime;w.step(0.1);assert_eq!(w.births,1);assert_eq!(w.agents.len(),1);}
    #[test] fn light_bounds() {let mut w=World::new(10,5);w.step(0.1);assert!(w.agents.iter().all(|a|(0.0..=1.0).contains(&a.light())));}
    #[test] fn canvas_clips() {let mut c=Canvas::new(1,1);c.dot(-1,0,1.0);c.dot(2,4,1.0);assert_eq!(c.cells[0].dots,0);}
}
