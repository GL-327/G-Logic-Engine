//! What it's all going to cost: a till receipt of everything that's been burst, broken open or shot.

use glengine::glam::{Vec2, Vec4};
use glengine::render::Ui;
use glengine::Context;

/// Lines on the receipt, and how long it stays up after the last of them, s.
const LINES: usize = 9;
const STAYS: f32 = 9.0;

pub struct Bill {
    prices: Vec<u32>,
    /// What's on it, latest last: the goods and how many of them in a row.
    lines: Vec<(usize, u32)>,
    /// Pence.
    pub total: u64,
    pub items: u32,
    last: f32,
}

pub fn pounds(pence: u64) -> String {
    let (pounds, pence) = (pence / 100, pence % 100);
    if pounds >= 1000 { format!("£{},{:03}.{pence:02}", pounds / 1000, pounds % 1000) } else { format!("£{pounds}.{pence:02}") }
}

impl Bill {
    pub fn new(prices: Vec<u32>) -> Self {
        Self { prices, lines: Vec::new(), total: 0, items: 0, last: f32::MIN }
    }

    pub fn update(&mut self, ctx: &mut Context) {
        for goods in ctx.take_spoiled() {
            self.total += self.prices.get(goods).copied().unwrap_or(0) as u64;
            self.items += 1;
            self.last = ctx.time;
            match self.lines.last_mut() {
                Some(line) if line.0 == goods => line.1 += 1,
                _ => self.lines.push((goods, 1)),
            }
        }
        let extra = self.lines.len().saturating_sub(LINES);
        self.lines.drain(..extra);
    }

    /// Hangs it from the top right of the screen.
    pub fn draw(&self, ctx: &mut Context, wide: f32) {
        let age = ctx.time - self.last;
        if self.items == 0 || age > STAYS {
            return;
        }
        let fade = ((STAYS - age) / 0.8).clamp(0.0, 1.0);
        const ACROSS: f32 = 236.0;
        const LINE: f32 = 16.0;
        let high = 92.0 + LINE * self.lines.len() as f32;
        let at = Vec2::new(wide - ACROSS - 18.0, -4.0 - 14.0 * (1.0 - ((age / 0.12).min(1.0))));
        let ink = |r: f32, g: f32, b: f32| Vec4::new(r, g, b, fade);
        let black = ink(0.09, 0.09, 0.1);
        ctx.ui.rect(at + Vec2::new(3.0, 3.0), Vec2::new(ACROSS, high), Vec4::new(0.0, 0.0, 0.0, 0.35 * fade));
        ctx.ui.rect(at, Vec2::new(ACROSS, high), Vec4::new(0.96, 0.955, 0.93, 0.97 * fade));
        // torn off along the bottom
        for k in 0..20 {
            let tooth = at + Vec2::new(ACROSS / 20.0 * k as f32, high);
            ctx.ui.rect(tooth, Vec2::new(ACROSS / 40.0, 4.0), Vec4::new(0.96, 0.955, 0.93, 0.97 * fade));
        }
        let middle = |ui: &mut Ui, y: f32, tall: f32, color: Vec4, text: &str| {
            let long = Ui::text_width(tall, text);
            ui.text(at + Vec2::new(0.5 * (ACROSS - long), y), tall, color, text);
        };
        middle(&mut ctx.ui, 14.0, 20.0, ink(0.72, 0.03, 0.05), "TESCO");
        middle(&mut ctx.ui, 36.0, 10.0, black, "Crown Centre, Stourbridge");
        for (k, &(goods, count)) in self.lines.iter().enumerate() {
            let y = 54.0 + LINE * k as f32;
            let price = pounds(self.prices.get(goods).copied().unwrap_or(0) as u64 * count as u64);
            let mut name = ctx.goods(goods).map_or(String::new(), |g| g.name.clone());
            if count > 1 {
                name = format!("{count} x {name}");
            }
            let room = ACROSS - 24.0 - Ui::text_width(11.0, &price) - 8.0;
            while Ui::text_width(11.0, &name) > room && name.pop().is_some() {}
            ctx.ui.text(at + Vec2::new(12.0, y), 11.0, black, name.trim_end());
            ctx.ui.text(at + Vec2::new(ACROSS - 12.0 - Ui::text_width(11.0, &price), y), 11.0, black, &price);
        }
        let y = high - 30.0;
        ctx.ui.rect(at + Vec2::new(12.0, y - 5.0), Vec2::new(ACROSS - 24.0, 1.0), black);
        let total = pounds(self.total);
        ctx.ui.text(at + Vec2::new(12.0, y), 15.0, black, "TOTAL");
        // small, or hundreds of them run into what they come to
        ctx.ui.text(at + Vec2::new(20.0 + Ui::text_width(15.0, "TOTAL"), y + 3.0), 11.0, black, &if self.items == 1 { "1 item".into() } else { format!("{} items", self.items) });
        ctx.ui.text(at + Vec2::new(ACROSS - 12.0 - Ui::text_width(15.0, &total), y), 15.0, black, &total);
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn money_reads_as_it_does_on_a_receipt() {
        assert_eq!(super::pounds(5), "£0.05");
        assert_eq!(super::pounds(12_345), "£123.45");
        assert_eq!(super::pounds(1_234_560), "£12,345.60");
    }
}
