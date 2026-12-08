use super::*;

pub(super) fn handle_keys(
    ctx: &egui::Context,
    note: &mut Note,
    i: usize,
    visible: &[usize],
    st: &mut EditorState,
    slash: Option<&[SlashItem]>,
    env: &mut Env,
) -> bool {
    let b = &note.blocks[i];
    let bid = b.id;
    let range = egui::TextEdit::load_state(ctx, tid(bid)).and_then(|s| s.cursor.char_range());
    let len = b.text.chars().count();
    let (cur, sel_lo, sel_hi) = match range {
        Some(r) => {
            let (a, z) = (r.primary.index.min(len), r.secondary.index.min(len));
            (a, a.min(z), a.max(z))
        }
        None => (len, len, len),
    };
    let has_sel = sel_lo != sel_hi;
    let none = Modifiers::NONE;
    let cmd = Modifiers::COMMAND;
    let cmd_shift = Modifiers {
        shift: true,
        ..Modifiers::COMMAND
    };

    if let Some(items) = slash {
        let n = items.len().max(1);
        if key(ctx, Key::ArrowDown, none) {
            st.slash_sel = (st.slash_sel + 1) % n;
            return false;
        }
        if key(ctx, Key::ArrowUp, none) {
            st.slash_sel = (st.slash_sel + n - 1) % n;
            return false;
        }
        if key(ctx, Key::Escape, none) {
            st.slash_dismissed = Some((bid, b.text.clone()));
            return false;
        }
        if key(ctx, Key::Enter, none) || key(ctx, Key::Tab, none) {
            if let Some(it) = items.get(st.slash_sel) {
                apply_cmd(note, i, it.cmd.clone(), st, env);
                return true;
            }
            st.slash_dismissed = Some((bid, b.text.clone()));
            return false;
        }
    }

    let kind = b.kind;
    if kind != BlockKind::Code && key(ctx, Key::Enter, none) {
        split(note, i, cur, st);
        return true;
    }
    if kind == BlockKind::Code && key(ctx, Key::Enter, cmd) {
        let nb = b.sibling(BlockKind::Paragraph);
        st.pending_focus = Some((nb.id, 0));
        note.blocks.insert(i + 1, nb);
        return true;
    }
    if !has_sel && cur == 0 && key(ctx, Key::Backspace, none) {
        return backspace(note, i, visible, st);
    }
    if !has_sel
        && cur == len
        && let Some(n) = first_text_after(note, visible, i)
        && key(ctx, Key::Delete, none)
    {
        let next = note.blocks.remove(n);
        note.blocks[i].text.push_str(&next.text);
        st.pending_focus = Some((bid, len));
        return true;
    }
    if key(ctx, Key::Tab, none) {
        return indent(note, i, true);
    }
    if key(ctx, Key::Tab, Modifiers::SHIFT) {
        return indent(note, i, false);
    }
    let rows = st.rows.filter(|r| r.0 == bid);
    let on_first = rows.map(|r| cur <= r.1).unwrap_or(cur == 0);
    let on_last = rows.map(|r| cur >= r.2).unwrap_or(cur == len);
    if on_first
        && !has_sel
        && let Some(p) = first_text_before(note, visible, i)
        && key(ctx, Key::ArrowUp, none)
    {
        st.pending_focus = Some((note.blocks[p].id, note.blocks[p].text.chars().count()));
        return false;
    }
    if on_last
        && !has_sel
        && let Some(n) = first_text_after(note, visible, i)
        && key(ctx, Key::ArrowDown, none)
    {
        st.pending_focus = Some((note.blocks[n].id, 0));
        return false;
    }
    if cur == 0
        && !has_sel
        && let Some(p) = first_text_before(note, visible, i)
        && key(ctx, Key::ArrowLeft, none)
    {
        st.pending_focus = Some((note.blocks[p].id, note.blocks[p].text.chars().count()));
        return false;
    }
    if cur == len
        && !has_sel
        && let Some(n) = first_text_after(note, visible, i)
        && key(ctx, Key::ArrowRight, none)
    {
        st.pending_focus = Some((note.blocks[n].id, 0));
        return false;
    }
    for (k, m, marker) in [
        (Key::B, cmd, "**"),
        (Key::I, cmd, "*"),
        (Key::E, cmd, "`"),
        (Key::X, cmd_shift, "~~"),
    ] {
        if kind != BlockKind::Code && key(ctx, k, m) {
            let t = &mut note.blocks[i].text;
            let (a, z) = (byte_idx(t, sel_lo), byte_idx(t, sel_hi));
            t.insert_str(z, marker);
            t.insert_str(a, marker);
            let m = marker.chars().count();
            set_cursor(ctx, bid, sel_lo + m, sel_hi + m);
            return true;
        }
    }
    if key(ctx, Key::D, cmd) {
        duplicate(note, i, st);
        return true;
    }
    if key(ctx, Key::ArrowUp, cmd_shift) {
        return move_block(note, i, true);
    }
    if key(ctx, Key::ArrowDown, cmd_shift) {
        return move_block(note, i, false);
    }
    false
}

pub(super) fn split(note: &mut Note, i: usize, cur: usize, st: &mut EditorState) {
    let b = &mut note.blocks[i];
    let (kind, depth) = (b.kind, b.depth);
    if b.text.is_empty() && kind != BlockKind::Paragraph {
        if kind.is_list() && depth > 0 {
            b.depth -= 1;
        } else {
            b.kind = BlockKind::Paragraph;
            b.checked = false;
        }
        return;
    }
    if cur == 0 && !b.text.is_empty() {
        let mut nb = b.sibling(if kind.is_list() {
            kind
        } else {
            BlockKind::Paragraph
        });
        if kind == BlockKind::Toggle {
            nb.checked = true;
        }
        note.blocks.insert(i, nb);
        st.pending_focus = Some((note.blocks[i + 1].id, 0));
        return;
    }
    let at = byte_idx(&b.text, cur);
    let tail = b.text.split_off(at);
    let open_toggle = kind == BlockKind::Toggle && b.checked;
    let new_kind = match kind {
        BlockKind::Bullet | BlockKind::Numbered | BlockKind::Todo => kind,
        BlockKind::Toggle if !open_toggle => BlockKind::Toggle,
        _ => BlockKind::Paragraph,
    };
    let mut nb = b.sibling(new_kind);
    nb.text = tail;
    nb.depth = if open_toggle { depth + 1 } else { depth };
    let pos = if kind == BlockKind::Toggle && !open_toggle {
        subtree_end(&note.blocks, i)
    } else {
        i + 1
    };
    st.pending_focus = Some((nb.id, 0));
    note.blocks.insert(pos, nb);
}

pub(super) fn backspace(
    note: &mut Note,
    i: usize,
    visible: &[usize],
    st: &mut EditorState,
) -> bool {
    let b = &mut note.blocks[i];
    if b.kind != BlockKind::Paragraph {
        b.kind = BlockKind::Paragraph;
        b.checked = false;
        return true;
    }
    if b.depth > 0 {
        let end = subtree_end(&note.blocks, i);
        for x in &mut note.blocks[i..end] {
            x.depth = x.depth.saturating_sub(1);
        }
        return true;
    }
    let pos = visible.iter().position(|&v| v == i).unwrap_or(0);
    let Some(p) = pos.checked_sub(1).map(|k| visible[k]) else {
        return false;
    };
    if note.blocks[p].kind.is_text() {
        let removed = note.blocks.remove(i);
        let pb = &mut note.blocks[p];
        let at = pb.text.chars().count();
        pb.text.push_str(&removed.text);
        st.pending_focus = Some((pb.id, at));
        true
    } else if note.blocks[i].text.is_empty() {
        let target = first_text_before(note, visible, i)
            .map(|j| (note.blocks[j].id, note.blocks[j].text.chars().count()));
        if target.is_some() {
            note.blocks.remove(i);
            st.pending_focus = target;
            true
        } else {
            false
        }
    } else {
        false
    }
}

pub(super) fn indent(note: &mut Note, i: usize, deeper: bool) -> bool {
    let end = subtree_end(&note.blocks, i);
    if deeper {
        if i == 0 || note.blocks[i].depth > note.blocks[i - 1].depth || note.blocks[i].depth >= 8 {
            return false;
        }
        for b in &mut note.blocks[i..end] {
            b.depth += 1;
        }
    } else {
        if note.blocks[i].depth == 0 {
            return false;
        }
        for b in &mut note.blocks[i..end] {
            b.depth = b.depth.saturating_sub(1);
        }
    }
    true
}

pub(super) fn duplicate(note: &mut Note, i: usize, st: &mut EditorState) {
    let end = subtree_end(&note.blocks, i);
    let copy: Vec<Block> = note.blocks[i..end]
        .iter()
        .map(|b| {
            let mut c = b.clone();
            c.id = pulsar_core::new_id();
            c
        })
        .collect();
    st.pending_focus = Some((copy[0].id, 0));
    note.blocks.splice(end..end, copy);
}

pub(super) fn move_block(note: &mut Note, i: usize, up: bool) -> bool {
    let end = subtree_end(&note.blocks, i);
    let d = note.blocks[i].depth;
    if up {
        let mut k = i;
        while k > 0 {
            k -= 1;
            if note.blocks[k].depth <= d {
                break;
            }
        }
        if k == i {
            return false;
        }
        move_range(&mut note.blocks, i, end, k);
    } else {
        if end >= note.blocks.len() {
            return false;
        }
        let next_end = subtree_end(&note.blocks, end);
        move_range(&mut note.blocks, i, end, next_end);
    }
    true
}

pub(super) fn apply_cmd(note: &mut Note, i: usize, cmd: Cmd, st: &mut EditorState, env: &mut Env) {
    let b = &mut note.blocks[i];
    b.text.clear();
    st.slash_sel = 0;
    let follow = match cmd {
        Cmd::Kind(k) => {
            b.kind = k;
            if k == BlockKind::Callout && b.src.is_empty() {
                b.src = "💡".into();
            }
            if k == BlockKind::Toggle {
                b.checked = true;
            }
            if k == BlockKind::Embed {
                b.src.clear();
                crate::embed::want_focus(b.id);
            }
            k == BlockKind::Divider || k == BlockKind::Embed
        }
        Cmd::NewPage => {
            b.kind = BlockKind::Page;
            env.actions.push(Action::NewSubpage(b.id));
            true
        }
        Cmd::NewDb => {
            b.kind = BlockKind::Database;
            env.actions.push(Action::NewDatabase(b.id));
            true
        }
        Cmd::LinkDb(d) => {
            b.kind = BlockKind::Database;
            b.target = Some(d);
            true
        }
        Cmd::LinkMenu => {
            b.kind = BlockKind::Paragraph;
            b.text = "/enlace ".into();
            st.pending_focus = Some((b.id, 8));
            return;
        }
        Cmd::LinkTo(t) => {
            b.kind = BlockKind::Paragraph;
            b.text = t;
            false
        }
        Cmd::Image => {
            // Se abre la ventanita Subir / Enlace en el propio bloque.
            b.kind = BlockKind::Image;
            b.text.clear();
            crate::embed::want_image_picker(b.id);
            true
        }
        Cmd::Equation => {
            b.kind = BlockKind::Equation;
            crate::math::want_edit(b.id);
            true
        }
        Cmd::Button => {
            b.kind = BlockKind::Button;
            b.text.clear();
            b.button = Some(Box::new(ButtonCfg {
                label: tr("editor.button").into(),
                ..Default::default()
            }));
            crate::button_ui::want_edit(b.id);
            true
        }
        Cmd::Board(t) => {
            b.kind = BlockKind::Board;
            b.board = Some(Box::new(crate::board::template(t)));
            true
        }
        Cmd::Columns(n) => {
            // El bloque actual pasa a ser la primera columna; se añaden las demás vacías.
            let g = pulsar_core::new_id();
            b.kind = BlockKind::Paragraph;
            b.depth = 0;
            b.group = g;
            b.col = 0;
            b.colw = 0.0;
            let mut rest: Vec<Block> = (1..n)
                .map(|c| {
                    let mut nb = Block::new(BlockKind::Paragraph);
                    nb.group = g;
                    nb.col = c;
                    nb
                })
                .collect();
            let end = subtree_end(&note.blocks, i);
            for b in &mut note.blocks[i + 1..end] {
                b.group = g;
            }
            // Un párrafo normal debajo para poder seguir escribiendo fuera de las columnas.
            if end >= note.blocks.len() {
                rest.push(Block::new(BlockKind::Paragraph));
            }
            note.blocks.splice(end..end, rest);
            st.pending_focus = Some((note.blocks[i].id, 0));
            return;
        }
    };
    if follow {
        let nb = note.blocks[i].sibling(BlockKind::Paragraph);
        st.pending_focus = Some((nb.id, 0));
        note.blocks.insert(i + 1, nb);
    } else {
        st.pending_focus = Some((note.blocks[i].id, 0));
    }
}

pub(super) fn apply_op(
    ctx: &egui::Context,
    note: &mut Note,
    op: RowOp,
    st: &mut EditorState,
    env: &mut Env,
) {
    let _ = ctx;
    match op {
        RowOp::Delete(i) if i < note.blocks.len() => {
            note.blocks.remove(i);
            if note.blocks.is_empty() {
                note.blocks.push(Block::new(BlockKind::Paragraph));
            }
        }
        RowOp::Color(i, fg, bg) if i < note.blocks.len() => {
            let b = &mut note.blocks[i];
            if let Some(c) = fg {
                b.color = c;
            }
            if let Some(c) = bg {
                b.bg = c;
            }
        }
        RowOp::Duplicate(i) if i < note.blocks.len() => duplicate(note, i, st),
        RowOp::Move(i, up) if i < note.blocks.len() => {
            move_block(note, i, up);
        }
        RowOp::TurnInto(i, k) if i < note.blocks.len() => {
            let b = &mut note.blocks[i];
            b.kind = k;
            if k == BlockKind::Callout && b.src.is_empty() {
                b.src = "💡".into();
            }
            st.pending_focus = Some((b.id, b.text.chars().count()));
        }
        RowOp::InsertSlash(i) if i < note.blocks.len() => {
            let end = subtree_end(&note.blocks, i);
            let mut nb = note.blocks[i].sibling(BlockKind::Paragraph);
            nb.text = "/".into();
            st.pending_focus = Some((nb.id, 1));
            note.blocks.insert(end, nb);
        }
        RowOp::Slash(i, cmd) if i < note.blocks.len() => apply_cmd(note, i, cmd, st, env),
        RowOp::ColTail(i) if i < note.blocks.len() => {
            let last = &note.blocks[i];
            if last.kind.is_text() && last.text.is_empty() {
                st.pending_focus = Some((last.id, 0));
            } else {
                let mut nb = last.sibling(BlockKind::Paragraph);
                nb.depth = 0;
                st.pending_focus = Some((nb.id, 0));
                let at = subtree_end(&note.blocks, i);
                note.blocks.insert(at, nb);
            }
        }
        RowOp::DividerFrom(i) if i < note.blocks.len() => {
            let nb = note.blocks[i].sibling(BlockKind::Paragraph);
            st.pending_focus = Some((nb.id, 0));
            note.blocks.insert(i + 1, nb);
        }
        RowOp::Uncolumn(i) if i < note.blocks.len() => {
            // Saca el bloque (y sus hijos) de las columnas y lo coloca debajo del grupo.
            let g = note.blocks[i].group;
            let end = subtree_end(&note.blocks, i);
            let mut seg: Vec<Block> = note.blocks.drain(i..end).collect();
            for b in &mut seg {
                b.group = 0;
                b.col = 0;
                b.colw = 0.0;
            }
            let mut pos = i;
            while pos < note.blocks.len() && note.blocks[pos].group == g {
                pos += 1;
            }
            note.blocks.splice(pos..pos, seg);
        }
        _ => {}
    }
}

pub(super) fn first_text_before(note: &Note, visible: &[usize], i: usize) -> Option<usize> {
    let pos = visible.iter().position(|&v| v == i)?;
    visible[..pos]
        .iter()
        .rev()
        .copied()
        .find(|&j| note.blocks[j].kind.is_text())
}

pub(super) fn first_text_after(note: &Note, visible: &[usize], i: usize) -> Option<usize> {
    let pos = visible.iter().position(|&v| v == i)?;
    visible[pos + 1..]
        .iter()
        .copied()
        .find(|&j| note.blocks[j].kind.is_text())
}
