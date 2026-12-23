//! 自动标记「黑名单」 on 小本本: its switch, the rating line, and the local battles to pick players from. The mark
//! itself is the 黑名单 tag in Notes, the same group as game import and manual chips: there is no list of its own.
use super::notebook::NOTE;
use super::*;
use radar_core::notes::{Notes, BLACKLIST};

const PAD: f32 = 16.0;
const HEAD: f32 = 44.0;
const BATTLE: f32 = 32.0;
const PLAYER: f32 = 28.0;

fn people(n: usize) -> String {
    crate::lang::fmt("{} 人", &[&n.to_string()])
}

/// `20261213_215811` -> `12-13 21:58`; anything else as the battle gave its own date and time.
fn when(id: &str, date_time: &str) -> String {
    match (id.get(4..6), id.get(6..8), id.get(9..11), id.get(11..13), id.as_bytes().get(8)) {
        (Some(m), Some(d), Some(h), Some(min), Some(b'_')) => format!("{m}-{d} {h}:{min}"),
        _ => date_time.to_string(),
    }
}

fn mode_name(mode: &str) -> String {
    crate::recent::BattleMode::from_key(mode).map_or_else(|| mode.to_string(), |m| crate::lang::t(m.label()).into_owned())
}

fn account(p: &Player) -> Option<u64> {
    p.account_id.as_deref()?.parse::<u64>().ok().filter(|n| *n > 0)
}

fn number(v: f64) -> String {
    if v.fract() == 0.0 { int(Some(v)) } else { format!("{v}") }
}

/// One player of an opened local battle: our side, name, ship, 评分, and the button that puts the 黑名单 tag on him
/// or takes it off again. Returns the row's bottom.
fn player_row(pen: &mut Pen, notes: &Notes, p: &Player, ally: bool, v: &View, left: f32, right: f32, y: f32) -> f32 {
    let Some(id) = account(p) else { return y };
    let marked = notes.has_tag(&id.to_string(), BLACKLIST);
    let (label, hit) = if marked {
        (crate::lang::t("已标记").into_owned(), Hit::BlRemove(id))
    } else {
        (crate::lang::t("标记").into_owned(), Hit::BlAdd(id))
    };
    let hover = v.hover == Some(hit);
    let ink = if marked { (12.0, 600, MUTE) } else { (12.0, 600, if hover { WHITE } else { NOTE }) };
    let bw = pen.wide(&label, ink) + 18.0;
    let btn = Rect::new(right - bw, y + 2.0, bw, 22.0);
    let ground = if marked {
        Color { a: if hover { 0.14 } else { 0.07 }, ..INK }
    } else if hover {
        NOTE
    } else {
        Color { a: 0.10, ..NOTE }
    };
    pen.fill(btn.x, btn.y, btn.w, btn.h, 4.0, ground);
    pen.put(&label, btn.x + btn.w / 2.0, btn.y + base(22.0, 12.0), Align::Center, ink);
    pen.hit(btn, hit);

    let baseline = y + base(PLAYER, 13.0);
    let side = if ally { crate::lang::t("我方") } else { crate::lang::t("敌方") };
    let (side, side_ink) = (side.into_owned(), if ally { US } else { THEM });
    pen.put(&side, left, baseline, Align::Left, (12.0, 600, side_ink));
    let name_x = left + 30.0;
    let rating = p.score.filter(|r| r.is_finite()).map_or_else(|| "–".into(), |r| format!("{} {}", crate::lang::t("评分"), int(Some(r))));
    let rw = pen.wide(&rating, (12.0, 500, MUTE));
    let rating_right = btn.x - 10.0;
    pen.put(&rating, rating_right, baseline, Align::Right, (12.0, 500, MUTE));

    // the room between the name's start and the rating is shared: a little under half for the ship, the rest for him
    let room = (rating_right - rw - 8.0 - name_x).max(0.0);
    let ship_room = if room >= 110.0 { (room * 0.42).clamp(30.0, 110.0) } else { 0.0 };
    let ship_x = rating_right - rw - 8.0 - ship_room;
    let ship = p.ship_name(v.prefs.zh).to_string();
    if ship_room > 0.0 {
        pen.cut(&ship, ship_x, baseline, ship_room, Align::Left, (12.0, 400, MUTE));
    }
    let name_room = (ship_x - 6.0 - name_x).max(20.0);
    pen.cut(&p.shown_name(), name_x, baseline, name_room, Align::Left, (13.0, 600, INK));
    y + PLAYER
}

/// The players of one opened local battle, both sides, bots and the user himself left out.
fn battle_players(pen: &mut Pen, notes: &Notes, b: &Battle, v: &View, left: f32, right: f32, mut y: f32) -> f32 {
    let mut any = false;
    for (ally, players) in [(true, &b.allies.players), (false, &b.enemies.players)] {
        for p in players {
            if p.is_self || p.status == "bot" || account(p).is_none() {
                continue;
            }
            any = true;
            y = player_row(pen, notes, p, ally, v, left + 8.0, right, y);
        }
    }
    if !any {
        pen.text("这局没有可标记的玩家", left + 8.0, y + base(24.0, 13.0), Align::Left, (13.0, 400, MUTE));
        y += 24.0;
    }
    y + 4.0
}

/// The whole card: fold/toggle in the header; the line under which the 黑名单 tag is put on; the local-battle picker.
/// The marked players themselves are listed by 小本本's own 黑名单 tag group below, not here. Returns its bottom.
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
    pen.put(&title, x0 + 18.0, top + base(44.0, 16.0), Align::Left, title_ink);
    let count = crate::lang::fmt("已标记 {} 人", &[&marked.to_string()]);
    pen.put(&format!("· {count}"), x0 + 18.0 + title_w + 8.0, top + base(44.0, 14.0), Align::Left, (14.0, 400, MUTE));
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
    y += 44.0;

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

    // ── the local battle records: open/close the picker, or how many there are
    let local_label = if d.bl_show > 0 { crate::lang::t("收起本地对局记录").into_owned() } else { crate::lang::t("从本地对局记录标记「黑名单」").into_owned() };
    let local_ink = (13.0, 600, WHITE);
    let local_w = pen.wide(&local_label, local_ink) + 28.0;
    let local = Rect::new(x0, y, local_w, 30.0);
    let local_ground = if v.hover == Some(Hit::BlLocal) { EVEN } else { NOTE };
    pen.fill(local.x, local.y, local.w, local.h, 6.0, local_ground);
    pen.put(&local_label, local.x + local.w / 2.0, local.y + base(30.0, 13.0), Align::Center, local_ink);
    pen.hit(local, Hit::BlLocal);
    let summary = match d.history {
        None => Some(crate::lang::t("读取本地对局记录中…").into_owned()),
        Some(h) => Some(crate::lang::fmt("本机 {} 局", &[&h.len().to_string()])),
    };
    if let Some(said) = summary {
        let room = (xr - local.right() - 12.0).max(0.0);
        if room > 20.0 {
            pen.ell(&said, xr, y + base(30.0, 13.0), room, Align::Right, (13.0, 400, MUTE));
        }
    }
    y += 30.0 + 8.0;

    if d.bl_show > 0 {
        match d.history {
            None => {
                pen.text("读取本地对局记录中…", x0, y + base(24.0, 14.0), Align::Left, (14.0, 400, MUTE));
                y += 24.0;
            }
            Some(h) if h.is_empty() => {
                pen.text("还没读取到本地对局记录", x0, y + base(24.0, 14.0), Align::Left, (14.0, 400, MUTE));
                y += 24.0;
            }
            Some(h) => {
                let shown = d.bl_show.min(h.len());
                for i in 0..shown {
                    let past = &h[i];
                    let b = &past.battle;
                    let open = d.bl_pick == Some(past.id.as_str());
                    let hit = Hit::BlBattle(i);
                    let row = Rect::new(left, y, width, BATTLE);
                    if open || v.hover == Some(hit) {
                        pen.fill(row.x, row.y, row.w, row.h, 5.0, HOVER);
                    }
                    pen.put(if open { "▾" } else { "▸" }, x0, y + base(BATTLE, 13.0), Align::Left, (13.0, 600, MUTE));
                    let line = format!(
                        "{} · {} · {} · {}",
                        when(&past.id, &b.date_time),
                        crate::battle::map_name(&b.map, pen.maps),
                        mode_name(&b.mode),
                        people(b.everyone().count()),
                    );
                    pen.cut(&line, x0 + 18.0, y + base(BATTLE, 14.0), xr - x0 - 18.0, Align::Left, (14.0, 500, INK));
                    pen.hit(row, hit);
                    y += BATTLE;
                    if open {
                        y = battle_players(pen, notes, b, v, x0, xr, y);
                    }
                }
                if h.len() > shown {
                    let more = crate::lang::fmt("显示更多（还有 {} 局）", &[&(h.len() - shown).to_string()]);
                    let more_ink = (13.0, 500, if v.hover == Some(Hit::BlMore) { INK } else { LINK });
                    let w = pen.wide(&more, more_ink);
                    pen.put(&more, x0, y + base(24.0, 13.0), Align::Left, more_ink);
                    pen.hit(Rect::new(x0 - 2.0, y, w + 8.0, 24.0), Hit::BlMore);
                    y += 24.0;
                }
            }
        }
        y += 6.0;
    }
    y += 12.0;
    pen.grow(card, y - top);
    y
}
