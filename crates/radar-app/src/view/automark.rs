//! 自动标记「黑名单」 on 小本本: its switch, the rating line, and the one-click over the local battle records. The
//! mark itself is the 黑名单 tag in Notes, the same group as game import and manual chips: there is no list of its own.
use super::notebook::NOTE;
use super::*;
use radar_core::notes::{Notes, BLACKLIST};

const PAD: f32 = 16.0;
const HEAD: f32 = 44.0;

fn number(v: f64) -> String {
    if v.fract() == 0.0 { int(Some(v)) } else { format!("{v}") }
}

/// The whole card: fold/toggle in the header; the line under which the 黑名单 tag is put on; the one-click mark over
/// the local battle records with its count (or the brief result of the last click) at the right. The marked players
/// themselves are listed by 小本本's own 黑名单 tag group below, not here. Returns its bottom.
pub(super) fn card(pen: &mut Pen, notes: &Notes, d: &Lists, v: &View, left: f32, top: f32, width: f32) -> f32 {
    let card = pen.card(top);
    let x0 = left + PAD;
    let xr = left + width - PAD;
    let mut y = top;
    let auto = &notes.auto_mark;
    let marked = notes.people.values().filter(|n| n.tags.iter().any(|t| t == BLACKLIST)).count();

    // ── the header: fold arrow, title and how many carry the tag, the on/off switch at the right
    let toggle_text = if auto.enabled { crate::lang::t("已开启").into_owned() } else { crate::lang::t("已关闭").into_owned() };
    let toggle_ink = (13.0, 600, if auto.enabled { WHITE } else { MUTE });
    let tw = pen.wide(&toggle_text, toggle_ink) + 24.0;
    let toggle = Rect::new(xr - tw, top + 10.0, tw, 24.0);
    if v.hover == Some(Hit::BlFold) {
        pen.fill(left, top, width, HEAD - 2.0, 7.0, HOVER);
    }
    pen.hit(Rect::new(left, top, (toggle.x - left - 4.0).max(0.0), HEAD), Hit::BlFold);
    pen.put(if d.bl_open { "▾" } else { "▸" }, x0, top + base(HEAD, 14.0), Align::Left, (14.0, 600, MUTE));
    let title = crate::lang::t("自动标记「黑名单」").into_owned();
    let title_ink = (16.0, 600, INK);
    let title_w = pen.wide(&title, title_ink);
    pen.put(&title, x0 + 18.0, top + base(HEAD, 16.0), Align::Left, title_ink);
    let count = crate::lang::fmt("已标记 {} 人", &[&marked.to_string()]);
    pen.put(&format!("· {count}"), x0 + 18.0 + title_w + 8.0, top + base(HEAD, 14.0), Align::Left, (14.0, 400, MUTE));
    let on_hover = v.hover == Some(Hit::BlEnabled);
    let ground = if auto.enabled {
        if on_hover { EVEN } else { THEM }
    } else if on_hover {
        Color { a: 0.18, ..INK }
    } else {
        Color { a: 0.08, ..INK }
    };
    pen.fill(toggle.x, toggle.y, toggle.w, toggle.h, 5.0, ground);
    pen.put(&toggle_text, toggle.x + toggle.w / 2.0, toggle.y + base(24.0, 13.0), Align::Center, toggle_ink);
    pen.hit(toggle, Hit::BlEnabled);
    y += HEAD;

    if !d.bl_open {
        pen.grow(card, y - top);
        return y;
    }

    // ── what the rule does: one sentence, wrapped; the tag is the ordinary 黑名单 tag (same group as the imports)
    let said = crate::lang::t("读取对局时，评分低于标准的玩家会自动贴上「黑名单」标签；和手动添加、游戏导入的黑名单是同一组。").into_owned();
    let lines = wrap(&said, xr - x0, &|s| pen.wide(s, (13.0, 400, MUTE)));
    for line in &lines {
        pen.put(line, x0, y + base(20.0, 13.0), Align::Left, (13.0, 400, MUTE));
        y += 20.0;
    }
    y += 8.0;

    // ── the line: 评分 below this number gets the tag; the number is a button that opens the box to change it
    let lead = crate::lang::t("自动标记标准：评分低于").into_owned();
    let base_y = y + base(28.0, 14.0);
    let lead_w = pen.wide(&lead, (14.0, 600, INK));
    pen.put(&lead, x0, base_y, Align::Left, (14.0, 600, INK));
    let value = number(auto.below);
    let vink = (15.0, 700, WHITE);
    let cw = pen.wide(&value, vink) + 24.0;
    let chip = Rect::new(x0 + lead_w + 8.0, y + 1.0, cw, 26.0);
    let edit = crate::lang::t("修改").into_owned();
    let hov = v.hover == Some(Hit::BlThreshold);
    let leink = (13.0, 500, if hov { INK } else { LINK });
    let lw = pen.wide(&edit, leink);
    pen.fill(chip.x, chip.y, chip.w, chip.h, 4.0, if hov { EVEN } else { NOTE });
    pen.put(&value, chip.x + chip.w / 2.0, chip.y + base(26.0, 15.0), Align::Center, vink);
    pen.put(&edit, chip.right() + 8.0, base_y, Align::Left, leink);
    pen.hit(Rect::new(chip.x, y, cw + 8.0 + lw + 8.0, 28.0), Hit::BlThreshold);
    y += 30.0;
    if !d.bl_error.is_empty() {
        pen.cut(d.bl_error, x0, y + base(22.0, 13.0), xr - x0, Align::Left, (13.0, 500, THEM));
        y += 22.0;
    }
    y += 4.0;

    // ── one click re-judges every player in the local battle records with the line above; the count of local
    //    battles stays at the right, and for two seconds the result of the click sits between it and the button
    let local_label = crate::lang::t("从本地对局记录一键标记").into_owned();
    let local_ink = (13.0, 600, WHITE);
    let local_w = pen.wide(&local_label, local_ink) + 28.0;
    let local = Rect::new(x0, y, local_w, 30.0);
    let local_ground = if v.hover == Some(Hit::BlLocal) { EVEN } else { NOTE };
    pen.fill(local.x, local.y, local.w, local.h, 6.0, local_ground);
    pen.put(&local_label, local.x + local.w / 2.0, local.y + base(30.0, 13.0), Align::Center, local_ink);
    pen.hit(local, Hit::BlLocal);
    let baseline = y + base(30.0, 13.0);
    let (count, count_ink) = match d.history {
        None => (crate::lang::t("读取本地对局记录中…").into_owned(), (13.0, 400, MUTE)),
        Some(h) => (crate::lang::fmt("本机 {} 局", &[&h.len().to_string()]), (13.0, 400, MUTE)),
    };
    let count_room = (xr - local.right() - 12.0).max(0.0);
    let count_w = pen.wide(&count, count_ink).min(count_room);
    pen.cut(&count, xr, baseline, count_w, Align::Right, count_ink);
    if let Some(flash) = d.bl_flash {
        let from = local.right() + 12.0;
        let room = (xr - count_w - 12.0 - from).max(0.0);
        if room > 12.0 {
            pen.cut(flash, from, baseline, room, Align::Left, (13.0, 600, NOTE));
        }
    }
    y += 30.0 + 12.0;
    pen.grow(card, y - top);
    y
}
