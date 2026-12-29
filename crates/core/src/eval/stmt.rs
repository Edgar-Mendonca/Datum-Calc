//! Regions worked out (0.3.6, out of eval.rs): a line's statement (assignments, checks, solve, optimise, plots,
//! studies, fits, ODEs, contour plots, units of the sheet's own), programs, tables and materials, and which names a
//! line defines and uses.
use super::*;
/// Every name a region of text defines: a program's function or the names it sets, else its line's.
pub(super) fn region_names(r: &Region) -> Vec<String> {
    if r.kind != Kind::Program { return defined_names(split_note(&r.text).0); }
    match crate::prog::names(&r.text) { (Some((n, _)), ..) => vec![n], (None, sets, loops) => sets.into_iter().filter(|n| !loops.contains(n)).collect() }
}

/// What a material's values are (0.3.3): typical values for a generic grade, which end of the ranges, and what they
/// are not.
pub(super) fn mat_basis(m: &MatOut) -> String {
    let which = match m.pick.as_str() { "low" => "the low end of each range", "high" => "the high end of each range", _ => "the middle of each range" };
    if m.draft { format!("Typical values for a generic grade ({which}), from published ranges. These are not design values, a standard's minimum values or a certificate's values: before relying on a result, check them against the governing standard or the supplier's certificate, or type the design values in as inputs.") }
    else { format!("Values for this grade ({which}) from the sources below: check them against the governing standard or the supplier's certificate for the product form and temperature used.") }
}

/// The names a line uses, as words of its text before any note (a material's names among them), line by line.
pub(super) fn words(t: &str) -> Vec<String> { t.lines().flat_map(|l| split_note(l).0.split(|c: char| !(c.is_alphanumeric() || c == '_' || c == '\'')).filter(|w| !w.is_empty()).map(canon).collect::<Vec<_>>()).collect() }

/// Names that come from a material's values, followed down the sheet (0.3.3): line by line within a region, a name
/// set from material values carries the materials on, one set from other values drops them; a check that uses them
/// says so.
pub(super) fn mat_uses(env: &mut Env, r: &Region, o: &mut RegionOut) {
    if !matches!(r.kind, Kind::Math | Kind::Check | Kind::Solve | Kind::Program | Kind::Table) || env.from_mat.is_empty() && o.check.is_none() { return; }
    let mut used: Vec<String> = vec![];
    let mut local: HashMap<String, Vec<String>> = HashMap::new();
    let look = |w: &String, local: &HashMap<String, Vec<String>>, env: &Env| local.get(w).cloned().or_else(|| env.from_mat.get(w).cloned()).unwrap_or_default();
    let mut lines: Vec<(Vec<String>, Vec<String>)> = vec![];
    if r.kind == Kind::Table {
        for c in r.data.get("cols").and_then(|c| c.as_array()).into_iter().flatten() {
            let (n, fx) = (c.get("name").and_then(|x| x.as_str()).unwrap_or(""), c.get("formula").and_then(|x| x.as_str()).unwrap_or(""));
            if !n.is_empty() { lines.push((vec![canon(n)], words(fx))); }
        }
    } else {
        for l in r.text.lines() {
            let code = split_note(l).0;
            // name = …, name(params) = … (its parameters are its own, not the sheet's), else a line that uses names.
            let eq = code.char_indices().find(|&(i, c)| c == '=' && !code[..i].ends_with(['<', '>', '=', '!']) && !code[i + 1..].starts_with('='));
            let lhs_ok = eq.is_some_and(|(i, _)| { let h = code[..i].trim(); !h.starts_with("solve") && !h.starts_with("check") && !h.contains(' ') && !h.is_empty() });
            match eq.filter(|_| lhs_ok) {
                Some((i, _)) => {
                    let h = code[..i].trim();
                    let (name, params) = match h.find('(') { Some(k) => (canon(&h[..k]), words(&h[k..])), None => (canon(h), vec![]) };
                    lines.push((vec![name], words(&code[i + 1..]).into_iter().filter(|w| !params.contains(w)).collect()));
                }
                None => lines.push((vec![], words(code))),
            }
        }
        // A line that sets names some other way (a solve, a program's loop) sets those it names.
        let mut more: Vec<String> = o.defs.iter().map(|d| d.name.clone()).chain(region_names(r).iter().map(|n| canon(n))).collect();
        if !o.name.is_empty() { more.push(o.name.clone()); }
        more.retain(|n| !lines.iter().any(|l| l.0.contains(n)));
        if !more.is_empty() { let all: Vec<String> = lines.iter().flat_map(|l| l.1.clone()).collect(); lines.push((more, all)); }
    }
    for (sets, uses) in lines {
        let mut m: Vec<String> = uses.iter().flat_map(|w| look(w, &local, env)).collect();
        m.sort();
        m.dedup();
        used.extend(m.iter().cloned());
        for n in sets { local.insert(n, m.clone()); }
    }
    for (n, m) in local { if m.is_empty() { env.from_mat.remove(&n); } else { env.from_mat.insert(n, m); } }
    used.sort();
    used.dedup();
    if o.check.is_some() && o.error.is_none() && !used.is_empty() {
        let w = if used.iter().any(|m| env.mat_draft.contains(m)) { format!("This check uses typical material values ({}), not design values: confirm them against the governing standard or the supplier's certificate before relying on it.", used.join(", ")) }
            else { format!("This check uses material values ({}): confirm them against the governing standard or the supplier's certificate for the product form and temperature used.", used.join(", ")) };
        o.warn = if o.warn.is_empty() { w } else { format!("{} {w}", o.warn) };
    }
}

/// A program region: a function for the lines below, or lines run once whose names are defined below.
pub(super) fn program(env: &mut Env, r: &Region, f: &Fmt, known: &mut Vec<String>, o: &mut RegionOut) {
    if r.text.trim().is_empty() { return; }
    let p = match crate::prog::parse(&r.text, known) {
        Ok(p) => p,
        Err(e) => { o.error = Some(ErrOut { msg: e.msg, from: e.at.0, to: e.at.1 }); o.latex = latex::escape_text(r.text.lines().next().unwrap_or("")); return; }
    };
    o.latex = p.tex.clone();
    if let Some((name, _)) = p.head.clone() {
        let k = canon(&name);
        if reserved(&k) { o.error = Some(ErrOut { msg: format!("{name} is a built-in function: choose another name."), from: 0, to: name.chars().count() }); return; }
        o.name = k.clone();
        env.funcs.remove(&k);
        env.odes.remove(&k);
        env.fitted.remove(&k);
        env.progs.insert(k, std::sync::Arc::new(p));
        known.push(name.clone());
        return;
    }
    let before: Vec<(String, Option<Val>, Option<crate::sym::RatF>)> = p.sets.iter().map(|n| { let k = canon(n); (k.clone(), env.vars.get(&k).cloned(), env.exprs.get(&k).cloned()) }).collect();
    let mut steps = 0;
    let res = crate::prog::exec(env, &p.body, &mut steps);
    let put_back = |env: &mut Env, k: &str, v: &Option<Val>, x: &Option<crate::sym::RatF>| {
        match v { Some(v) => { env.vars.insert(k.to_string(), v.clone()); } None => { env.vars.remove(k); } }
        if let Some(x) = x { env.exprs.insert(k.to_string(), x.clone()); }
    };
    for (k, v, x) in before.iter().filter(|b| res.is_err() || p.loops.iter().any(|n| canon(n) == b.0)) { put_back(env, k, v, x); }
    match res {
        Err(e) => { o.error = Some(ErrOut { msg: e.msg, from: e.at.0, to: e.at.1 }); }
        Ok(_) => {
            for n in p.sets.iter().filter(|n| !p.loops.contains(n) && !env.vars.contains_key(&canon(n))) { env.unset.insert(canon(n)); }
            let (mut texts, mut texes) = (vec![], vec![]);
            for name in p.sets.iter().filter(|n| !p.loops.contains(n)) {
                let k = canon(name);
                let Some(v) = env.vars.get(&k).cloned() else { continue };
                let (t, tx, value, unit) = show_val(&v, "", f);
                texts.push(format!("{k} = {t}"));
                texes.push(format!("{} = {tx}", latex::name(name)));
                o.defs.push(VarOut { name: k.clone(), tex: latex::name(name), value, unit: unit.clone(), id: r.id });
                if !unit.is_empty() { env.shown.insert(k.clone(), unit); }
                known.push(name.clone());
            }
            o.result = texts.join(", ");
            o.result_tex = if texes.is_empty() { String::new() } else { format!("\\Rightarrow\\; {}", texes.join(",\\; ")) };
        }
    }
}

/// Is this the sheet's own unit, defined further down (not yet known)?
pub(super) fn env_unit_later(env: &Env, name: &str) -> bool { env.later_units.contains(name) && units::find(name).is_none() }

thread_local! { pub(super) static LATER_UNITS: std::cell::RefCell<std::collections::HashSet<String>> = Default::default(); }
/// The same, for the display unit of a result (set where the sheet starts).
pub(super) fn env_has_later_unit(u: &str) -> bool { LATER_UNITS.with(|l| l.borrow().contains(u)) }

/// The expressions of a statement.
pub(super) fn stmt_nodes(st: &Stmt) -> Vec<&Node> {
    match st {
        Stmt::Assign { e, .. } | Stmt::Func { e, .. } | Stmt::Check { e } | Stmt::UnitDef { e, .. } | Stmt::Show { e } => vec![e],
        Stmt::Range { start, next, end, .. } => [Some(start), next.as_ref(), Some(end)].into_iter().flatten().collect(),
        Stmt::Solve { lhs, rhs, lo, hi, .. } => vec![lhs, rhs, lo, hi],
        Stmt::SolveSys { eqs, vars } => eqs.iter().flat_map(|(a, b)| [a, b]).chain(vars.iter().map(|v| &v.1)).collect(),
        Stmt::Optimize { f, vars, range, cons, .. } => std::iter::once(f).chain(vars.iter().map(|v| &v.1)).chain(range.iter().flat_map(|r| [&r.1, &r.2])).chain(cons.iter().flat_map(|c| [&c.0, &c.2])).collect(),
        Stmt::Fit { model, xs, ys, params, .. } => [model, xs, ys].into_iter().chain(params.iter().filter_map(|p| p.1.as_ref())).collect(),
        Stmt::Ode { eqs, lo, hi, inits, .. } => eqs.iter().map(|e| &e.1).chain([lo, hi]).chain(inits.iter().map(|i| &i.1)).collect(),
        Stmt::Plot { ys, lo, hi, .. } => ys.iter().chain([lo, hi]).collect(),
        Stmt::Contour { z, x, y } => vec![z, &x.1, &x.2, &y.1, &y.2],
        Stmt::Study { outs, lo, next, hi, .. } => outs.iter().chain([Some(lo), next.as_ref(), hi.as_ref()].into_iter().flatten()).collect(),
        Stmt::Empty => vec![],
    }
}

/// A number with a unit, then × or ÷ (typed without spaces, as a unit is) and a name of the sheet's that is also a unit
/// symbol: (the number and unit typed, the name). `2 N * L` with spaces is a product meant as such.
pub(super) fn clash(n: &Node, known: &[String], code: &str) -> Option<(String, String)> {
    fn first(n: &Node) -> Option<&str> { match &n.e { E::Var(v) => Some(v), E::Bin(_, a, _) | E::Index(a, _) => first(a), _ => None } }
    // The number just before the operator: 2*998 kg/m^3 and −998 kg/m^3 end in 998 kg.
    fn last(n: &Node) -> Option<&Node> { match &n.e { E::Num(_, Some(_)) => Some(n), E::Bin("*" | "/", _, b) => last(b), E::Neg(a) => last(a), _ => None } }
    match &n.e {
        E::Bin(op, a, b) => {
            if matches!(*op, "*" | "/") {
                if let (Some(num), Some(v)) = (last(a), first(b)) {
                    let gap: String = code.chars().skip(num.at.1).take(b.at.0.saturating_sub(num.at.1)).collect();
                    if let E::Num(_, Some(u)) = &num.e {
                        if !gap.contains(' ') && known.iter().any(|k| k == v) && units::find(v).is_some() { return Some((format!("{} {}", typed_num(num), u.text), v.to_string())); }
                    }
                }
            }
            clash(a, known, code).or_else(|| clash(b, known, code))
        }
        E::Neg(a) | E::Group(a) | E::Unit(a, _) | E::Im(_, a) => clash(a, known, code),
        E::Call(_, args) => args.iter().find_map(|x| clash(x, known, code)),
        E::Mat(_, rows) => rows.iter().flatten().find_map(|x| clash(x, known, code)),
        E::Index(a, ix) => clash(a, known, code).or_else(|| ix.iter().find_map(|x| clash(x, known, code))),
        E::Var(_) | E::Num(..) => None,
    }
}

pub(super) fn typed_num(n: &Node) -> String { match &n.e { E::Num(x, _) => { let t = format!("{x}"); if t.len() > 12 { format!("{x:e}") } else { t } } _ => String::new() } }

/// Every name in an expression.
pub(super) fn names_in(n: &Node, out: &mut Vec<String>) {
    match &n.e {
        E::Var(v) => out.push(v.clone()),
        E::Neg(a) | E::Group(a) | E::Unit(a, _) | E::Im(_, a) => names_in(a, out),
        E::Bin(_, a, b) => { names_in(a, out); names_in(b, out); }
        E::Call(_, a) => a.iter().for_each(|x| names_in(x, out)),
        E::Mat(_, rows) => rows.iter().flatten().for_each(|x| names_in(x, out)),
        E::Index(a, i) => { names_in(a, out); i.iter().for_each(|x| names_in(x, out)); }
        E::Num(..) => {}
    }
}

/// A model as a sum of signed terms: a + b*Q − c*Q^2 → (+, a), (+, b*Q), (−, c*Q^2).
pub(super) fn terms<'a>(n: &'a Node, sign: f64, out: &mut Vec<(f64, &'a Node)>) {
    match &n.e {
        E::Bin("+", a, b) => { terms(a, sign, out); terms(b, sign, out); }
        E::Bin("-", a, b) => { terms(a, sign, out); terms(b, -sign, out); }
        E::Neg(a) => terms(a, -sign, out),
        E::Group(a) => terms(a, sign, out),
        _ => out.push((sign, n)),
    }
}

/// Which parameter a term is proportional to: Some(None) for a term with none, Some(Some(j)) when parameter j
/// appears once as a factor (b, b*Q, Q^2*c, b*Q/D), None when the term is not linear in the parameters.
pub(super) fn factor_of(t: &Node, names: &[String]) -> Option<Option<usize>> {
    let mut all = vec![];
    names_in(t, &mut all);
    let used: Vec<usize> = all.iter().filter_map(|n| names.iter().position(|p| *p == canon(n))).collect();
    if used.is_empty() { return Some(None); }
    if used.len() != 1 { return None; }
    let p = &names[used[0]];
    fn has(n: &Node, p: &str) -> bool { let mut a = vec![]; names_in(n, &mut a); a.iter().any(|x| canon(x) == p) }
    fn factor(n: &Node, p: &str) -> bool {
        match &n.e {
            E::Var(v) => canon(v) == p,
            E::Group(a) | E::Neg(a) => factor(a, p),
            E::Bin("*", a, b) => (factor(a, p) && !has(b, p)) || (factor(b, p) && !has(a, p)),
            E::Bin("/", a, b) => factor(a, p) && !has(b, p),
            _ => false,
        }
    }
    factor(t, p).then_some(Some(used[0]))
}

/// Every name a line defines: one, or the unknowns of `solve … for x = g, y = g`.
pub(super) fn defined_names(t: &str) -> Vec<String> {
    let Ok(toks) = parse::lex(t) else { return vec![] };
    if matches!(toks.first().map(|x| &x.0), Some(parse::Tok::Id(w)) if w == "ode") {
        let to = toks.iter().position(|x| x.0 == parse::Tok::Id("for".into())).unwrap_or(toks.len());
        let mut out = vec![];
        for j in 1..to {
            if let (parse::Tok::Id(n), Some((parse::Tok::Op("="), _))) = (&toks[j].0, toks.get(j + 1)) {
                let base = n.trim_end_matches('\'');
                for k in 0..=n.len() - base.len() { out.push(format!("{base}{}", "'".repeat(k))); }
            }
        }
        return out;
    }
    if matches!(toks.first().map(|x| &x.0), Some(parse::Tok::Id(w)) if w == "fit") {
        let mut out: Vec<String> = toks.get(1).and_then(|x| if let parse::Tok::Id(n) = &x.0 { Some(n.clone()) } else { None }).into_iter().collect();
        if let Some(k) = toks.iter().position(|x| x.0 == parse::Tok::Id("for".into())) {
            for j in k + 1..toks.len() { if let (parse::Tok::Id(n), Some(prev)) = (&toks[j].0, toks.get(j - 1)) { if matches!(&prev.0, parse::Tok::Op(",")) || prev.0 == parse::Tok::Id("for".into()) { out.push(n.clone()); } } }
        }
        return out;
    }
    if matches!(toks.first().map(|x| &x.0), Some(parse::Tok::Id(w)) if w == "minimize" || w == "maximize") {
        let Some(k) = toks.iter().position(|x| x.0 == parse::Tok::Id("for".into())) else { return vec![] };
        let to = toks.iter().position(|x| x.0 == parse::Tok::Id("with".into())).unwrap_or(toks.len()).max(k + 1);
        let sys: Vec<String> = (k + 1..to).filter_map(|j| match (&toks[j].0, toks.get(j + 1).map(|x| &x.0)) { (parse::Tok::Id(n), Some(parse::Tok::Op("="))) => Some(n.clone()), _ => None }).collect();
        if !sys.is_empty() { return sys; }
        return match toks.get(k + 1) { Some((parse::Tok::Id(n), _)) => vec![n.clone()], _ => vec![] };
    }
    if matches!(toks.first().map(|x| &x.0), Some(parse::Tok::Id(w)) if w == "solve") {
        if let Some(k) = toks.iter().position(|x| x.0 == parse::Tok::Id("for".into())) {
            let sys: Vec<String> = (k + 1..toks.len()).filter_map(|j| match (&toks[j].0, toks.get(j + 1).map(|x| &x.0)) { (parse::Tok::Id(n), Some(parse::Tok::Op("="))) => Some(n.clone()), _ => None }).collect();
            if !sys.is_empty() { return sys; }
        }
    }
    defined_name(t).into_iter().collect()
}

/// The name a line defines (`x = …`, `f(x) = …`, `solve … for x in …`), without parsing it fully.
pub(super) fn defined_name(t: &str) -> Option<String> {
    let toks = parse::lex(t).ok()?;
    match (toks.first().map(|x| &x.0), toks.get(1).map(|x| &x.0)) {
        (Some(parse::Tok::Id(w)), _) if w == "solve" || w == "minimize" || w == "maximize" => toks.iter().position(|x| x.0 == parse::Tok::Id("for".into())).and_then(|i| match toks.get(i + 1) { Some((parse::Tok::Id(n), _)) => Some(n.clone()), _ => None }),
        (Some(parse::Tok::Id(n)), Some(parse::Tok::Op("=" | "("))) if n != "check" && n != "plot" => Some(n.clone()),
        _ => None,
    }
}

/// A complex number written out, such as 3 + 4j, -2j or (8 + 6j) Ω: an input, so its value is not repeated.
pub(super) fn complex_literal(n: &Node) -> bool {
    fn lit(n: &Node, im: &mut bool) -> bool {
        match &n.e {
            E::Num(..) => true,
            E::Im(..) => { *im = true; true }
            E::Neg(x) | E::Group(x) | E::Unit(x, _) => lit(x, im),
            E::Bin("+" | "-", a, b) => lit(a, im) && lit(b, im),
            _ => false,
        }
    }
    let mut im = false;
    lit(n, &mut im) && im
}

/// `\\mathrm{j}` for j or i when the sheet has no name of that spelling.
pub(super) fn imag_unit(env: &Env, v: &str) -> Option<String> {
    matches!(v, "i" | "j").then_some(()).filter(|_| !env.vars.contains_key(v)).map(|_| format!("\\mathrm{{{v}}}"))
}

/// The expression with each name replaced by its value in the unit it is shown in; π and e stay symbols.
pub(super) fn substituted(env: &Env, e: &Node, f: &Fmt) -> String {
    let has_name = |n: &Node| { let mut st = vec![n]; while let Some(x) = st.pop() { match &x.e { E::Var(v) if !matches!(canon(v).as_str(), "π" | "e") && !(matches!(v.as_str(), "i" | "j") && !env.vars.contains_key(v.as_str())) => return true, E::Neg(a) | E::Group(a) => st.push(a), E::Bin(_, a, b) => { st.push(a); st.push(b); } E::Call(_, a) => st.extend(a.iter()), _ => {} } } false };
    if !has_name(e) { return String::new(); }
    let sub = |name: &str| -> Option<String> {
        let k = canon(name);
        if k == "π" || k == "e" { return None; }
        if let Some(t) = imag_unit(env, name) { return Some(t); }
        let v = env.vars.get(&k).cloned().or_else(|| constant(&k).filter(|v| !v.cx())).filter(|v| !v.vec && !v.logic)?;
        // An angle is put in as radians: e^(0.3·2.840 rad), not e^(0.3·162.7°), which reads as 48.8 in the exponent.
        let want = if units::is_none(&v.dim) && v.dim[7] != 0 { "rad" } else { env.shown.get(&k).map(|u| u.as_str()).unwrap_or("") };
        let t = show_val(&v, want, f).1;
        // A complex value inside a product is bracketed: (3 + 4j) · 2.
        Some(if v.cx() && !t.starts_with("\\left(") { format!("\\left({t}\\right)") } else { t })
    };
    latex::node_with(e, &sub)
}

pub(super) fn region(env: &mut Env, r: &Region, f: &Fmt, known: &mut Vec<String>, subst: bool) -> RegionOut {
    let mut o = RegionOut { id: r.id, ..Default::default() };
    env.steps = 0;
    env.calls = 0;
    if r.kind == Kind::Table { table(env, r, f, known, &mut o); return o; }
    if r.kind == Kind::Material { material(env, r, f, known, &mut o); return o; }
    if r.kind == Kind::Program { program(env, r, f, known, &mut o); return o; }
    if !matches!(r.kind, Kind::Math | Kind::Check | Kind::Solve | Kind::Plot) || r.text.trim().is_empty() { return o; }
    // Text after # describes the line: `Q = 120 m^3/h  # design flow`.
    let (code, note) = split_note(&r.text);
    o.note = note.into();
    let st = match parse::statement(code, known) {
        Ok(s) => s,
        Err(mut e) => {
            // A unit of the sheet's own used above its line.
            if let Some(u) = env.later_units.iter().find(|u| e.msg.starts_with(&format!("“{u}” is not a unit")) || e.msg.ends_with(&format!("before “{u}”."))) { e.msg = format!("{u} is a unit defined further down: move its line above this one."); }
            o.error = Some(ErrOut { msg: e.msg, from: e.at.0, to: e.at.1 });
            o.latex = latex::escape_text(code);
            if let Some(n) = defined_name(code) { o.name = canon(&n); }
            return o;
        }
    };
    // A name of the sheet's that is also a unit's symbol stops a unit after a number (998 kg/m^3 divides by the m above):
    // say so, and how to write the unit.
    // The line's own names (a function's parameters, the unknown of solve or plot) are meant as names.
    let own: Vec<String> = match &st { Stmt::Func { params, .. } => params.clone(), Stmt::Solve { var, .. } | Stmt::Plot { var, .. } | Stmt::Study { var, .. } | Stmt::Fit { var, .. } | Stmt::Ode { var, .. } => vec![var.clone()], Stmt::SolveSys { vars, .. } => vars.iter().map(|v| v.0.clone()).collect(), Stmt::Optimize { vars, range, .. } => vars.iter().map(|v| v.0.clone()).chain(range.iter().map(|r| r.0.clone())).collect(), Stmt::Contour { x, y, .. } => vec![x.0.clone(), y.0.clone()], _ => vec![] };
    let sheet_names: Vec<String> = known.iter().filter(|k| !own.contains(k)).cloned().collect();
    let full = |name: &str| units::list().into_iter().find(|u| u.0 == name).map(|u| u.1).unwrap_or("the unit");
    if let Some((unit, name)) = stmt_nodes(&st).into_iter().find_map(|n| clash(n, &sheet_names, code)) {
        o.warn = format!("After {unit}, {name} is read as your name {name} defined above, not {name} the unit ({}). For the unit, put the units in brackets, such as 998 (kg/m^3); or give your {name} another name.", full(&name));
    } else if let Some(name) = parse::names_read_as_units().into_iter().find(|n| sheet_names.contains(n)) {
        o.warn = format!("In brackets after a number, {name} is read as the unit {name} ({}), not your name {name}: brackets after a number hold units. For your name, write the number and a *: 1.5*({name}…).", full(&name));
    }
    if r.kind == Kind::Check && !matches!(st, Stmt::Check { .. } | Stmt::Empty) {
        o.latex = latex::stmt(&st);
        o.error = Some(ErrOut { msg: "A check starts with “check”, such as check sigma <= sigma_allow.".into(), from: 0, to: code.chars().count() });
        return o;
    }
    // j and i, when they are the imaginary unit rather than a name of the sheet, are drawn upright like a unit.
    let bound: Vec<&str> = match &st { Stmt::Func { params, .. } => params.iter().map(|p| p.as_str()).collect(), Stmt::Solve { var, .. } | Stmt::Plot { var, .. } | Stmt::Study { var, .. } => vec![var.as_str()], Stmt::SolveSys { vars, .. } => vars.iter().map(|v| v.0.as_str()).collect(), Stmt::Fit { var, .. } | Stmt::Ode { var, .. } => vec![var.as_str()], Stmt::Optimize { vars, range, .. } => vars.iter().map(|v| v.0.as_str()).chain(range.iter().map(|r| r.0.as_str())).collect(), Stmt::Contour { x, y, .. } => vec![x.0.as_str(), y.0.as_str()], _ => vec![] };
    o.latex = latex::stmt_with(&st, &|v| imag_unit(env, v).filter(|_| !bound.contains(&v)));
    // simplify, expand and factor give an exact expression, not a value.
    let sym_call = |e: &Node| match &e.e { E::Call(fname, args) if crate::sym::OPS.contains(&fname.as_str()) && args.len() == 1 => Some((fname.clone(), args[0].clone())), _ => None };
    let symbolic = match &st { Stmt::Show { e } => sym_call(e).map(|c| (None, c, e.at)), Stmt::Assign { name, e, .. } => sym_call(e).map(|c| (Some(name.clone()), c, e.at)), _ => None };
    if let Some((name, (op, arg), at)) = symbolic {
        let nm = |v: &str| latex::name(v);
        let res = crate::sym::from_node(&arg, &|v| env.look(v)).and_then(|r| {
            let (t, x) = if op == "factor" {
                let (mut n, mut d) = (crate::sym::factor(&r.num)?, crate::sym::factor(&r.den)?);
                // One whole-number constant on each side: 3/(2(x + 1)(x − 1)), not (3/2)/((x + 1)(x − 1)).
                if r.den.as_const() != Some(crate::sym::Q::ONE) { let q = crate::sym::Q::new(n.c.n * d.c.d, n.c.d * d.c.n).map_err(|e| e.to_string())?; (n.c, d.c) = (crate::sym::Q::int(q.n), crate::sym::Q::int(q.d)); }
                let (nt, nx) = crate::sym::factored_text(&n, &nm);
                if r.den.as_const() == Some(crate::sym::Q::ONE) { (nt, nx) } else { let (dt, dx) = crate::sym::factored_text(&d, &nm); (format!("{}/{}", crate::sym::bracket(nt, crate::sym::factored_term(&n)), crate::sym::bracket(dt, crate::sym::factored_atom(&d))), format!("\\frac{{{nx}}}{{{dx}}}")) }
            } else { crate::sym::ratf_text(&r, &nm) };
            Ok((r, t, x))
        });
        match res {
            Ok((r, t, x)) => {
                o.result = t.clone();
                o.value = t;
                o.result_tex = x;
                if let Some(n) = name {
                    o.name = canon(&n);
                    env.vars.remove(&canon(&n));
                    env.exprs.insert(canon(&n), r);
                    known.push(n);
                }
            }
            Err(m) => { o.error = Some(ErrOut { msg: m, from: at.0, to: at.1 }); if let Some(n) = name { o.name = canon(&n); } }
        }
        return o;
    }
    let res: R<()> = (|| {
        match &st {
            Stmt::Empty => {}
            Stmt::UnitDef { name, at, e } => {
                // A sheet written before 0.3.1 that defined a standard volume itself keeps its own definition.
                let own_std = units::STANDARD.contains(&name.as_str()) || units::GAUGE.contains(&name.as_str());
                if units::find(name).is_some() && !own_std { return fail(format!("{name} is a unit already: choose another symbol."), *at); }
                // Words the sheet reads as keywords or functions cannot be units.
                if ["for", "in", "to", "from", "log", "if", "else", "while", "end", "break", "return", "check", "solve", "plot", "fit", "ode", "unit", "then", "and", "or", "not", "minimize", "maximize", "with", "study", "contour"].contains(&name.as_str()) || builtin_name(name) || FUNCTIONS.iter().any(|f| f.0.split('(').next() == Some(name.as_str())) {
                    return fail(format!("{name} is a word the sheet reads itself: choose another symbol for the unit."), *at);
                }
                // A name anywhere on the sheet (above, or further down) would be read two ways.
                if env.vars.contains_key(&canon(name)) || env.funcs.contains_key(&canon(name)) || env.progs.contains_key(&canon(name)) || env.odes.contains_key(&canon(name)) || env.later.contains_key(&canon(name)) || constant(&canon(name)).is_some() {
                    return fail(format!("{} is a name on this sheet already: choose another symbol for the unit.", show(&canon(name))), *at);
                }
                if !name.chars().all(|c| c.is_alphanumeric() || c == '_') { return fail("A unit's symbol is letters and digits, such as bbl or kWh_th.", *at); }
                let v = env.eval(e)?;
                real(&v, "A unit", e.at)?;
                if v.many() { return fail("A unit is one value, such as 158.987 L.", e.at); }
                if gauge(&v) { return fail("A unit cannot be a gauge pressure; use a pressure (bar).", e.at); }
                if v.abs { return fail("A unit cannot be an absolute temperature; use a difference (K).", e.at); }
                if v.x().is_infinite() { return fail("This unit is too large to hold (beyond about 10³⁰⁸ in SI).", e.at); }
                if !(v.x() > 0.0 && v.x().is_finite()) { return fail("A unit is a size above zero.", e.at); }
                units::custom_add(name, v.x(), v.dim);
                if own_std { o.warn = format!("{name} is built in from 0.3.1 as {}; this sheet's own definition is used here. Delete this line to use the built-in one.", if units::GAUGE.contains(&name.as_str()) { "a gauge pressure, over the atmosphere" } else { "a standard volume of gas, counted in moles" }); }
                let (t, tx, _, _) = show_val(&v, "", f);
                o.result = format!("1 {name} = {t}");
                o.result_tex = tx;
                // Written as a number with its unit (158.987 L), the value is not repeated.
                o.input = matches!(e.e, E::Num(..));
            }
            Stmt::Ode { eqs, var, lo, hi, inits } => {
                let (a, b) = (env.eval(lo)?, env.eval(hi)?);
                real(&a, "The range", lo.at)?;
                real(&b, "The range", hi.at)?;
                if a.many() || b.many() { return fail("The range goes between single values.", (lo.at.0, hi.at.1)); }
                // A bare 0 at either end takes the other end's unit (for t in 0 .. 10 s); not an absolute temperature's.
                let bare = |v: &Val| v.x() == 0.0 && units::is_none(&v.dim);
                if (bare(&a) && b.abs) || (bare(&b) && a.abs) { return fail(if gauge(&a) || gauge(&b) { "Give 0 with its unit here: 0 barg and 0 bar are not the same pressure." } else { "Give 0 with its unit here: 0 °C or 0 K are not the same temperature." }, (lo.at.0, hi.at.1)); }
                let a = if bare(&a) { Val { dim: b.dim, ..a } } else { a };
                let b = if bare(&b) { Val { dim: a.dim, ..b } } else { b };
                let (a, b) = same_turns(a, b);
                same_or(&a, &b, "use", hi.at)?;
                if b.x().partial_cmp(&a.x()) != Some(std::cmp::Ordering::Greater) || !(b.x() - a.x()).is_finite() { return fail("The range must go from a smaller to a larger value.", (lo.at.0, hi.at.1)); }
                let tdim = a.dim;
                if var.ends_with('\'') { return fail("The variable after for is a plain name, such as t.", lo.at); }
                // The states: each equation's name and its lower derivatives (x'' gives x and x'), in order.
                let span = (eqs[0].1.at.0, eqs[eqs.len() - 1].1.at.1);
                let mut states: Vec<(String, usize, Option<usize>)> = vec![]; // name, equation, index of the next state
                for (k, (n, _)) in eqs.iter().enumerate() {
                    let base = n.trim_end_matches('\'');
                    let order = n.len() - base.len();
                    if order > 4 { return fail("At most a fourth derivative.", span); }
                    for j in 0..order {
                        let s = format!("{base}{}", "'".repeat(j));
                        if states.iter().any(|x| x.0 == s) { return fail(format!("{} has two equations.", show(&canon(&s))), span); }
                        if canon(&s) == canon(var) { return fail(format!("{} is the variable the equations run over; name the state otherwise.", show(&canon(var))), span); }
                        let next = (j + 1 < order).then_some(states.len() + 1);
                        states.push((s, k, next));
                    }
                }
                if states.len() > 20 { return fail("At most 20 states.", span); }
                for (k, (n, x)) in inits.iter().enumerate() { if inits[..k].iter().any(|(m, _)| canon(m) == canon(n)) { return fail(format!("{} has two starting values.", show(&canon(n))), x.at); } }
                for (n, x) in inits { if !states.iter().any(|s| canon(&s.0) == canon(n)) { return fail(format!("{} is not one of these equations' states: they are {}.", show(&canon(n)), states.iter().map(|s| show(&canon(&s.0))).collect::<Vec<_>>().join(", ")), x.at); } }
                // Starting values give the units: each derivative is its state's units per unit of time (a bare 0 takes them).
                let mut y0 = vec![];
                let mut vals: Vec<Val> = vec![];
                for (k, (s, _, _)) in states.iter().enumerate() {
                    let Some((_, x)) = inits.iter().find(|(n, _)| canon(n) == canon(s)) else { return fail(format!("Give a starting value for {}: … from {} = …", show(&canon(s)), s), span) };
                    let mut v = env.eval(x)?.one();
                    real(&v, "A starting value", x.at)?;
                    if v.many() { return fail("A starting value is one value.", x.at); }
                    let lower = (k > 0 && states[k - 1].2 == Some(k)).then(|| vals[k - 1].dim);
                    if let Some(d) = lower {
                        let want = units::div(&d, &tdim);
                        if v.x() == 0.0 && units::is_none(&v.dim) { v.dim = want; }
                        if !units::same(&v.dim, &want) { return fail(format!("{} is the rate of {}, so it is in {} per {}; this is {}.", show(&canon(s)), show(&canon(&states[k - 1].0)), dim_name(&d), dim_name(&tdim), dim_name(&v.dim)), x.at); }
                        v.abs = false;
                    }
                    y0.push(v.x());
                    vals.push(v);
                }
                let keys: Vec<String> = states.iter().map(|s| canon(&s.0)).chain([canon(var)]).collect();
                let saved: Vec<Option<Val>> = keys.iter().map(|k| env.vars.get(k).cloned()).collect();
                let restore = |env: &mut Env| for (k, s) in keys.iter().zip(&saved) { match s { Some(v) => { env.vars.insert(k.clone(), v.clone()); } None => { env.vars.remove(k); } } };
                let mut rhs = |t: f64, y: &[f64]| -> R<Vec<f64>> {
                    env.vars.insert(canon(var), Val { v: vec![t], dim: tdim, abs: a.abs, ..Default::default() });
                    for (k, s) in states.iter().enumerate() { env.vars.insert(canon(&s.0), Val { v: vec![y[k]], ..vals[k].clone() }); }
                    let mut d = vec![0.0; states.len()];
                    for (k, s) in states.iter().enumerate() {
                        d[k] = match s.2 {
                            Some(next) => y[next],
                            None => {
                                let e = &eqs[s.1].1;
                                let v = env.eval(e)?;
                                real(&v, "A derivative", e.at)?;
                                if v.many() { return fail("A derivative is one value at each time.", e.at); }
                                let want = units::div(&vals[k].dim, &tdim);
                                if !units::same(&v.dim, &want) { return fail(format!("{} must be in {} per {} (the units of {} over time); this is {}.{}", show(&canon(&eqs[s.1].0)), dim_name(&vals[k].dim), dim_name(&tdim), show(&canon(&s.0)), dim_name(&v.dim), if units::same(&v.dim, &vals[k].dim) && units::same(&tdim, &[0, 0, 1, 0, 0, 0, 0, 0]) { " Divide it by a time, such as -x/(1 s)." } else { "" }), e.at); }
                                v.x()
                            }
                        };
                    }
                    Ok(d)
                };
                let f0 = match rhs(a.x(), &y0) { Ok(v) => v, Err(e) => { restore(env); return Err(e); } };
                let scale: Vec<f64> = y0.iter().zip(&f0).map(|(y, d)| if *y != 0.0 { y.abs() } else if *d != 0.0 { d.abs() * (b.x() - a.x()) } else { 1.0 }).collect();
                let solved = crate::ode::solve(&mut rhs, a.x(), b.x(), y0, &scale);
                restore(env);
                // The end of the range in the unit it was typed in (100 s, not 1.667 min).
                let unit_of = |n: &Node| match &n.e { E::Num(_, Some(u)) => Some(u.text.clone()), E::Neg(x) => match &x.e { E::Num(_, Some(u)) => Some(u.text.clone()), _ => None }, _ => None };
                let typed = unit_of(hi).or_else(|| unit_of(lo)).unwrap_or_default();
                let at_t = |t: f64| show_val(&Val { v: vec![t], ..b.clone() }, &typed, f).0;
                let path = match solved {
                    Ok(p) => p,
                    Err((t, Some(e))) => return Err(Error { msg: format!("At {} = {}: {}", show(&canon(var)), at_t(t), e.msg), at: e.at }),
                    Err((t, None)) => return fail(format!("The solution changes too fast to follow after {} = {} (the equations may be stiff, or blow up): try a shorter range or other values.", show(&canon(var)), at_t(t)), span),
                };
                let sol = std::sync::Arc::new(crate::ode::Solved { path, dims: vals.iter().map(|v| v.dim).collect(), abs: vals.iter().map(|v| v.abs).collect(), tdim, tabs: a.abs });
                // Each state is a function of time for the lines below; the line shows the values at the end.
                let (end, end_tex, _, xu_end) = show_val(&b, &typed, f);
                let (mut texts, mut texes) = (vec![], vec![]);
                let last = sol.path.ys.last().cloned().unwrap_or_default();
                for (k, (s, _, _)) in states.iter().enumerate() {
                    let key = canon(s);
                    env.funcs.remove(&key);
                    env.progs.remove(&key);
                    env.fitted.remove(&key);
                    env.odes.insert(key.clone(), (sol.clone(), k, false));
                    let (t, tx, _, _) = show_val(&Val { v: vec![last[k]], ..vals[k].clone() }, "", f);
                    texts.push(format!("{key} = {t}"));
                    texes.push(format!("{} = {tx}", latex::name(s)));
                    known.push(s.clone());
                }
                // Each equation's own derivative (h' for h' = …, y'' for y'' = …) is a function too.
                for (n, _) in eqs {
                    let base = n.trim_end_matches('\'');
                    let last = format!("{base}{}", "'".repeat(n.len() - base.len() - 1));
                    if let Some(k) = states.iter().position(|s| s.0 == last) {
                        let key = canon(n);
                        env.funcs.remove(&key);
                        env.progs.remove(&key);
                        env.fitted.remove(&key);
                        env.odes.insert(key, (sol.clone(), k, true));
                        known.push(n.clone());
                    }
                }
                o.name = canon(&states[0].0);
                o.result = format!("at {} = {end}: {}", show(&canon(var)), texts.join(", "));
                o.result_tex = format!("\\text{{at }} {} = {end_tex}:\\; {}", latex::name(var), texes.join(",\\; "));
                // A plot of the states themselves (not their derivatives) that share the first one's units.
                let base: Vec<usize> = (0..states.len()).filter(|k| *k == 0 || states[k - 1].2 != Some(*k)).filter(|k| units::same(&vals[*k].dim, &vals[0].dim)).collect();
                let n = 121;
                let xs: Vec<f64> = (0..n).map(|i| a.x() + (b.x() - a.x()) * i as f64 / (n - 1) as f64).collect();
                let mut p = PlotOut::default();
                // The time axis in the unit of the end of the range (0 .. 10 min reads in min, not ms).
                let xu = xu_end;
                let (xk, xo, _) = units::display(b.x(), &shown_dim(&b), b.abs, &xu, f.us);
                p.xs = xs.iter().map(|x| (x - xo) / xk).collect();
                p.xlabel = show(&canon(var));
                p.xunit = xu;
                let mut big = 0.0f64;
                for k in &base {
                    let ys: Vec<f64> = xs.iter().map(|x| sol.path.at(*k, *x)).collect();
                    big = ys.iter().fold(big, |m, v| m.max(v.abs()));
                    p.series.push(Series { label: show(&canon(&states[*k].0)), ys, ..Default::default() });
                }
                let (yk, yo, yl) = units::display(big, &shown_dim(&vals[0]), vals[0].abs, &r.unit, f.us);
                for s in &mut p.series { for v in &mut s.ys { *v = (*v - yo) / yk; } }
                p.yunit = yl;
                o.plot = Some(p);
            }
            Stmt::Fit { name, var, model, xs, ys, params } => {
                let (xv, yv) = (env.eval(xs)?, env.eval(ys)?);
                for (v, n) in [(&xv, xs), (&yv, ys)] {
                    real(v, "fit", n.at)?;
                    if !v.vec || v.mat() { return fail("The data are two vectors of the same length, such as two columns of a table.", n.at); }
                }
                let m = xv.v.len();
                if yv.v.len() != m { return fail(format!("The data have {m} x values and {} y values: they need the same number.", yv.v.len()), (xs.at.0, ys.at.1)); }
                for (v, n, w) in [(&xv, xs, "x"), (&yv, ys, "y")] {
                    if let Some(i) = v.v.iter().position(|x| !x.is_finite()) { return fail(format!("Value {} of the {w} data is empty or not a number.", i + 1), n.at); }
                }
                let mut in_model = vec![];
                names_in(model, &mut in_model);
                let in_model: Vec<String> = in_model.iter().map(|n| canon(n)).collect();
                for (k, p) in params.iter().enumerate() {
                    let c = canon(&p.0);
                    if c == canon(var) { return fail(format!("{} is the model's variable, not a parameter.", show(&c)), model.at); }
                    if params[..k].iter().any(|q| canon(&q.0) == c) { return fail(format!("{} is listed twice.", show(&c)), model.at); }
                    if !in_model.contains(&c) { return fail(format!("{} is listed but is not in the model.", show(&c)), model.at); }
                }
                // The parameters: as listed, or every name in the model the sheet does not define (not the variable, not a constant).
                let names: Vec<String> = if params.is_empty() {
                    let mut all = vec![];
                    names_in(model, &mut all);
                    let mut ps: Vec<String> = vec![];
                    for n in all { let k = canon(&n); if k != canon(var) && !env.vars.contains_key(&k) && constant(&k).is_none() && imag_unit(env, &n).is_none() && !ps.contains(&k) { ps.push(k); } }
                    ps
                } else { params.iter().map(|p| canon(&p.0)).collect() };
                if names.is_empty() {
                    let mut all = vec![];
                    names_in(model, &mut all);
                    let mut taken: Vec<String> = all.iter().map(|n| canon(n)).filter(|k| *k != canon(var) && env.vars.contains_key(k)).collect();
                    taken.dedup();
                    return fail(if taken.is_empty() { "This model has nothing to fit: name its parameters, such as a + b*Q.".to_string() } else { format!("Every name in this model is defined on the sheet already: list the parameters to fit after for, such as … for {}.", taken.join(", ")) }, model.at);
                }
                if names.len() > 10 { return fail("A fit has at most 10 parameters.", model.at); }
                if m < names.len() { return fail(format!("{} parameters need at least {} data points; there are {m}.", names.len(), names.len()), (xs.at.0, ys.at.1)); }
                if m > 100_000 { return fail("A fit takes at most 100,000 points.", (xs.at.0, ys.at.1)); }
                let mut keys: Vec<String> = names.clone();
                keys.push(canon(var));
                let saved: Vec<Option<Val>> = keys.iter().map(|k| env.vars.get(k).cloned()).collect();
                let restore = |env: &mut Env| for (k, s) in keys.iter().zip(&saved) { match s { Some(v) => { env.vars.insert(k.clone(), v.clone()); } None => { env.vars.remove(k); } } };
                let xi = |i: usize| Val { v: vec![xv.v[i]], dim: xv.dim, abs: xv.abs, ..Default::default() };
                let units_out: std::cell::RefCell<Vec<String>> = Default::default();
                let found: R<(Vec<Val>, f64)> = (|| {
                    let mut ts = vec![];
                    terms(model, 1.0, &mut ts);
                    let lin: Option<Vec<Option<usize>>> = ts.iter().map(|(_, t)| factor_of(t, &names)).collect();
                    let guesses = params.iter().all(|p| p.1.is_some()) && !params.is_empty();
                    match lin {
                        // Linear in its parameters: y − (known terms) = Σ p_j g_j(x), solved at once; each p_j takes y's units over g_j's.
                        Some(which) if !guesses => {
                            let (mut a, mut b) = (vec![vec![0.0; names.len()]; m], vec![0.0; m]);
                            let mut gdim: Vec<Option<Dim>> = vec![None; names.len()];
                            for i in 0..m {
                                env.vars.insert(canon(var), xi(i));
                                let mut rest = yv.v[i];
                                for ((sign, t), w) in ts.iter().zip(&which) {
                                    if let Some(j) = w { env.vars.insert(names[*j].clone(), Val::plain(1.0)); }
                                    let g = env.eval(t)?;
                                    real(&g, "fit", t.at)?;
                                    if g.many() { return fail("Each term of the model is one value at each point.", t.at); }
                                    match w {
                                        Some(j) => {
                                            if gdim[*j].is_some_and(|d| !units::same(&d, &g.dim)) { return fail(format!("{} multiplies terms in different units, so it cannot have one unit.", show(&names[*j])), t.at); }
                                            gdim[*j] = Some(g.dim);
                                            a[i][*j] += sign * g.x();
                                        }
                                        None => { same_or(&yv, &g, "add", t.at)?; rest -= sign * g.x(); }
                                    }
                                }
                                b[i] = rest;
                            }
                            let p = crate::solve::lstsq(&a, &b).ok_or_else(|| Error { msg: "The data do not fix every parameter (they are not independent here): check the model, or give more points with different x values.".into(), at: model.at })?;
                            let ymax = yv.v.iter().fold(0.0f64, |m, v| m.max(v.abs()));
                            let vals: Vec<Val> = p.iter().enumerate().zip(&gdim).map(|((j, v), d)| {
                                // A coefficient whose whole contribution is round-off beside the data is zero.
                                let gmax = a.iter().fold(0.0f64, |m, r| m.max(r[j].abs()));
                                let v = if (v * gmax).abs() <= 1e-12 * ymax { 0.0 } else { *v };
                                let d = d.unwrap_or(NONE);
                                let abs = yv.abs && units::is_none(&d);
                                // An absolute temperature of 0 °C up to round-off is 0 °C.
                                let v = if abs && (v - 273.15).abs() <= 1e-12 * ymax { 273.15 } else { v };
                                Val { abs, ..Val::num(v, units::div(&yv.dim, &d)) }
                            }).collect();
                            {
                                    let shown = |n: &Node, v: &Val| match &n.e { E::Var(k) => env.shown.get(&canon(k)).cloned(), _ => None }.unwrap_or_else(|| show_val(v, "", f).3);
                                    let (yu, xu) = (shown(ys, &yv), shown(xs, &xv));
                                    *units_out.borrow_mut() = gdim.iter().map(|d| {
                                        let d = d.unwrap_or(NONE);
                                        if units::is_none(&d) { return yu.clone(); }
                                        (-6i8..=6).filter(|k| *k != 0).find(|k| units::same(&units::pow(&xv.dim, *k), &d)).map(|k| {
                                            // A slope of an absolute temperature is a difference: K for °C, Δ°F for °F.
                                            let yy = if yu.is_empty() { "1".to_string() } else { yu.replace("°C", "K").replace("°F", "Δ°F") };
                                            // Brackets only around a compound unit: m/s, m/(m³/h).
                                            let xu = if xu.contains(['/', '·', '*', ' ']) { format!("({xu})") } else { xu.clone() };
                                            match k { 1 => format!("{yy}/{xu}"), -1 => format!("{yy}*{xu}"), k if k > 0 => format!("{yy}/{xu}^{k}"), k => format!("{yy}*{xu}^{}", -k) }
                                        }).unwrap_or_default()
                                    }).collect();
                            }
                            Ok((vals, 0.0))
                        }
                        // Not linear (or guesses given): Levenberg–Marquardt from the guesses, which give the units.
                        _ => {
                            let gs: Vec<Val> = names.iter().map(|n| params.iter().find(|p| canon(&p.0) == *n).and_then(|p| p.1.as_ref())).map(|g| g.map(|g| env.eval(g).map(Val::one))).collect::<Option<R<Vec<Val>>>>().ok_or_else(|| Error { msg: format!("This model is not linear in its parameters as written: multiply out brackets such as 2*(a + b*x), or give each parameter a starting guess, such as fit {name}({var}) = … to …, … for {} = 1, …", names[0]), at: model.at })??;
                            for (g, p) in gs.iter().zip(params) { real(g, "A starting guess", p.1.as_ref().map(|n| n.at).unwrap_or(model.at))?; if g.many() { return fail("A starting guess is one value.", model.at); } }
                            if m > 5000 { return fail("A fit from starting guesses takes at most 5,000 points.", (xs.at.0, ys.at.1)); }
                            let cs: Vec<f64> = gs.iter().map(|g| if g.x() != 0.0 { g.x().abs() } else { 1.0 }).collect();
                            let ys_scale = (yv.v.iter().map(|v| v * v).sum::<f64>() / m as f64).sqrt().max(1e-300);
                            let evals = std::cell::Cell::new(0usize);
                            let resid = |env: &mut Env, p: &[f64]| -> R<Vec<f64>> {
                                evals.set(evals.get() + m);
                                for (k, (n, g)) in names.iter().zip(&gs).enumerate() { env.vars.insert(n.clone(), Val { v: vec![p[k]], ..g.clone() }); }
                                (0..m).map(|i| {
                                    env.vars.insert(canon(var), xi(i));
                                    let f = env.eval(model)?;
                                    real(&f, "fit", model.at)?;
                                    if f.many() { return fail("The model is one value at each point.", model.at); }
                                    same_or(&yv, &f, "compare", model.at)?;
                                    Ok((f.x() - yv.v[i]) / ys_scale)
                                }).collect()
                            };
                            let mut p: Vec<f64> = gs.iter().map(|g| g.x()).collect();
                            let mut r = resid(env, &p)?;
                            if r.iter().any(|v| !v.is_finite()) { return fail("The model cannot be worked out at every point from these guesses.", model.at); }
                            let ss = |r: &[f64]| r.iter().map(|v| v * v).sum::<f64>();
                            let n = p.len();
                            let mut lam: f64 = 1e-3;
                            let mut settled = false;
                            for step in 0..300 {
                                // The Jacobian in relative parameters, then a damped step, the damping eased when a step helps.
                                let mut aug = vec![vec![0.0; n]; m + n];
                                for j in 0..n {
                                    let h = 1e-7 * if p[j] != 0.0 { p[j].abs() } else { cs[j] };
                                    let mut ph = p.clone();
                                    ph[j] += h;
                                    let rh = resid(env, &ph)?;
                                    for i in 0..m { aug[i][j] = (rh[i] - r[i]) / h * cs[j]; }
                                    if step == 0 && (0..m).all(|i| aug[i][j] == 0.0) { return fail(format!("{} does not change the model at its starting guess, so the data cannot fix it: try another guess.", show(&names[j])), model.at); }
                                }
                                let d: Vec<f64> = (0..n).map(|j| (0..m).map(|i| aug[i][j] * aug[i][j]).sum::<f64>().sqrt().max(1e-12)).collect();
                                let mut rhs: Vec<f64> = r.iter().map(|v| -v).collect();
                                rhs.extend(std::iter::repeat_n(0.0, n));
                                let mut moved = false;
                                for _ in 0..30 {
                                    for j in 0..n { aug[m + j].iter_mut().for_each(|x| *x = 0.0); aug[m + j][j] = lam.sqrt() * d[j]; }
                                    let Some(dy) = crate::solve::lstsq(&aug, &rhs) else { lam *= 10.0; continue };
                                    let pn: Vec<f64> = p.iter().zip(&dy).zip(&cs).map(|((a, d), c)| a + d * c).collect();
                                    match resid(env, &pn) {
                                        Ok(rn) if rn.iter().all(|v| v.is_finite()) && ss(&rn) < ss(&r) => {
                                            let small = dy.iter().all(|d| d.abs() < 1e-10) || (ss(&r) - ss(&rn)) <= 1e-14 * ss(&r).max(1e-300);
                                            p = pn; r = rn; lam = (lam / 10.0).max(1e-12);
                                            moved = true;
                                            settled = small;
                                            break;
                                        }
                                        _ => lam *= 10.0,
                                    }
                                    if evals.get() > 3_000_000 { break; }
                                }
                                // No step helps even with heavy damping: a minimum (the gradient is as small as it gets).
                                if !moved { settled = true; }
                                if settled || evals.get() > 3_000_000 { break; }
                            }
                            if !settled { return fail("The fit did not settle from these guesses: try guesses closer to the answer.", model.at); }
                            // Each parameter in its guess's unit (h/m³ as typed, not s/m³).
                            *units_out.borrow_mut() = names.iter().map(|nm| params.iter().find(|q| canon(&q.0) == *nm).and_then(|q| q.1.as_ref()).and_then(|g| match &g.e { E::Num(_, Some(u)) => Some(u.text.clone()), E::Neg(x) => match &x.e { E::Num(_, Some(u)) => Some(u.text.clone()), _ => None }, _ => None }).unwrap_or_default()).collect();
                            Ok((p.iter().zip(&gs).map(|(v, g)| Val { v: vec![*v], ..g.clone() }).collect(), 0.0))
                        }
                    }
                })();
                let (vals, _) = match found { Ok(x) => x, Err(e) => { restore(env); return Err(e); } };
                // How well it fits: R² = 1 − Σ(y − f)²/Σ(y − ȳ)².
                for (n, v) in names.iter().zip(&vals) { env.vars.insert(n.clone(), v.clone()); }
                let mut sse = 0.0;
                for (i, y) in yv.v.iter().enumerate() {
                    env.vars.insert(canon(var), xi(i));
                    match env.eval(model) { Ok(f) => sse += (f.x() - y).powi(2), Err(e) => { restore(env); return Err(e); } }
                }
                let mean = yv.v.iter().sum::<f64>() / m as f64;
                let sst: f64 = yv.v.iter().map(|y| (y - mean).powi(2)).sum();
                match saved.last().cloned().flatten() { Some(v) => { env.vars.insert(canon(var), v); } None => { env.vars.remove(&canon(var)); } }
                let (mut texts, mut texes) = (vec![], vec![]);
                let want = units_out.into_inner();
                for (k, (n, v)) in names.iter().zip(&vals).enumerate() {
                    let w = want.get(k).filter(|u| !u.is_empty() && units::parse(u).is_ok_and(|x| units::same(&x.dim, &v.dim))).map(|u| u.as_str()).unwrap_or("");
                    let (t, tx, value, unit) = show_val(v, w, f);
                    texts.push(format!("{n} = {t}"));
                    texes.push(format!("{} = {tx}", latex::name(n)));
                    o.defs.push(VarOut { name: n.clone(), tex: latex::name(n), value, unit: unit.clone(), id: r.id });
                    if !unit.is_empty() { env.shown.insert(n.clone(), unit); }
                    env.exprs.remove(n);
                    known.push(n.clone());
                }
                let ysq: f64 = yv.v.iter().map(|y| y * y).sum();
                let r2t = if sst > 0.0 { format!("{:.4}", 1.0 - sse / sst) } else if sse <= 1e-20 * ysq.max(1e-300) { "1".into() } else { "—".into() };
                // Names of the model the fit did not change (from the sheet, or constants such as e and g) are said.
                let mut held: Vec<String> = in_model.iter().filter(|k| **k != canon(var) && !names.contains(k) && **k != "π").cloned().collect();
                held.dedup();
                held.sort();
                held.dedup();
                let held_t = if held.is_empty() { String::new() } else { format!("; {} as defined", held.iter().map(|h| show(h)).collect::<Vec<_>>().join(", ")) };
                o.result = format!("{}; R² = {r2t}{held_t}", texts.join(", "));
                o.result_tex = format!("\\Rightarrow\\; {},\\quad R^2 = {r2t}", texes.join(",\\; "));
                o.name = canon(name);
                env.exprs.remove(&canon(name));
                env.progs.remove(&canon(name));
                env.odes.remove(&canon(name));
                env.funcs.insert(canon(name), (vec![var.clone()], model.clone()));
                env.fitted.insert(canon(name), names.iter().cloned().zip(vals.iter().cloned()).collect());
                known.push(name.clone());
            }
            Stmt::Assign { name, e, .. } => {
                o.name = canon(name);
                let mut v = env.eval(e)?;
                // A study holds this input at one of its values.
                if let Some((k, h)) = env.held.clone().filter(|h| h.0 == canon(name) && !env.held_used) {
                    if !units::same(&v.dim, &h.dim) || v.abs != h.abs { return fail(format!("The study gives {} in {}, but this line makes it {}.", show(&k), dim_name(&h.dim), dim_name(&v.dim)), e.at); }
                    v = h;
                    env.held_used = true;
                }
                o.input = matches!(e.e, E::Num(..)) || matches!(&e.e, E::Neg(x) if matches!(x.e, E::Num(..))) || complex_literal(e);
                if subst && !o.input { o.subst_tex = substituted(env, e, f); }
                // An input keeps the unit it was typed in (8356 cm⁴ stays cm⁴), unless it belongs to the other unit system.
                let typed = match &e.e { E::Num(_, Some(u)) | E::Unit(_, u) => Some(u.text.clone()), E::Im(_, x) => match &x.e { E::Num(_, Some(u)) => Some(u.text.clone()), _ => None }, E::Neg(x) => match &x.e { E::Num(_, Some(u)) => Some(u.text.clone()), _ => None }, _ => None };
                match typed.filter(|t| r.unit.trim().is_empty() && (units::system(t).is_none_or(|us| us == f.us) || !units::has_ladder(&v.dim, f.us))) {
                    Some(t) => set_result(&mut o, &v, &Region { unit: t, ..r.clone() }, f),
                    None => set_result(&mut o, &v, r, f),
                }
                env.exprs.remove(&canon(name)); env.vars.insert(canon(name), v);
                known.push(name.clone());
            }
            Stmt::Func { name, params, e } => {
                o.name = canon(name);
                env.exprs.remove(&canon(name));
                env.progs.remove(&canon(name));
                env.fitted.remove(&canon(name));
                env.odes.remove(&canon(name));
                env.funcs.insert(canon(name), (params.clone(), e.clone()));
                known.push(name.clone());
            }
            Stmt::Range { name, start, next, end, .. } => {
                o.name = canon(name);
                let v = range_vals(env, start, next.as_ref(), end)?;
                set_result(&mut o, &v, r, f);
                env.exprs.remove(&canon(name)); env.vars.insert(canon(name), v);
                known.push(name.clone());
            }
            Stmt::Check { e } => {
                let E::Bin(op, a, b) = &e.e else { return fail("A check compares two values: check a <= b.", e.at) };
                if !matches!(*op, "<" | "<=" | ">" | ">=" | "==" | "!=") { return fail("A check compares two values with <, <=, >, >= or ==.", e.at); }
                let (x, y) = same_turns(env.eval(a)?.one(), env.eval(b)?.one());
                if (radians(&x) && bare_hz(&y)) || (bare_hz(&x) && radians(&y)) {
                    o.warn = "One side is in 1/s and the other an angular speed (rad/s or rpm): the 1/s is taken as rad/s. Give it in Hz if it counts cycles, or in rad/s, to say which.".into();
                }
                real(&x, "A check", a.at)?;
                real(&y, "A check", b.at)?;
                let t = bin(op, x.clone(), y.clone(), e.at, b.at)?;
                if subst { o.subst_tex = substituted(env, e, f); }
                if t.many() { return fail("A check needs single values, not vectors (use max or min).", e.at); }
                let pass = t.x() != 0.0;
                // A utilisation of absolute temperatures (in kelvin) means nothing: 30 °C against 60 °C is not 91 %.
                let ratio = match *op { _ if x.abs || y.abs => None, "<" | "<=" if y.x() != 0.0 => Some(x.x() / y.x()), ">" | ">=" if x.x() != 0.0 => Some(y.x() / x.x()), _ => None };
                // The left side reads in the check's own unit, else in the unit its name is shown in (3 %, not 0.03).
                let want = if r.unit.trim().is_empty() { match &a.e { E::Var(n) => env.shown.get(&canon(n)).cloned().unwrap_or_default(), _ => String::new() } } else { r.unit.clone() };
                let (lt, _, _, lu) = show_val(&x, &want, f);
                let (rt, _, _, _) = show_val(&y, &lu, f);
                o.check = Some(CheckOut { pass, ratio, lhs: lt, rhs: rt, op: op.to_string() });
                let sym = match *op { "<=" => "≤", ">=" => "≥", "!=" => "≠", "==" => "=", o => o };
                o.result = format!("{} ({} {sym} {})", if pass { "PASS" } else { "FAIL" }, o.check.as_ref().unwrap().lhs, o.check.as_ref().unwrap().rhs);
            }
            Stmt::Solve { lhs, rhs, var, lo, hi } => {
                o.name = canon(var);
                let (a, b) = (env.eval(lo)?, env.eval(hi)?);
                real(&a, "solve", lo.at)?;
                real(&b, "solve", hi.at)?;
                let (a, b) = same_turns(a, b);
                same_or(&a, &b, "use", hi.at)?;
                let k = canon(var);
                let saved = env.vars.get(&k).cloned();
                let mut first_err: Option<Error> = None;
                let mut evals = 0usize;
                let mut fx = |x: f64| -> f64 {
                    evals += 1;
                    env.vars.insert(k.clone(), Val { v: vec![x], ..a.clone() });
                    match env.eval(lhs).and_then(|l| { let rr = env.eval(rhs)?; real(&l, "solve", lhs.at)?; real(&rr, "solve", rhs.at)?; if l.many() || rr.many() { return fail("solve needs an equation between single values; for a vector or matrix equation use lsolve, or solve its entries together.", (lhs.at.0, rhs.at.1)); } same_or(&l, &rr, "compare", rhs.at)?; let (l, rr) = same_turns(l, rr); Ok(l.x() - rr.x()) }) {
                        Ok(v) => v,
                        Err(e) => { if first_err.is_none() { first_err = Some(e); } f64::NAN }
                    }
                };
                let root = crate::solve::root_checked(&mut fx, a.x(), b.x());
                // How closely the two sides agree at the root, against the size of the equation over the range (the sides at
                // the root and at both ends): f(x) = 0 has a right side of zero, and its left near zero at the root.
                let agree = root.as_ref().ok().and_then(|(x, _)| {
                    let mut sides = |x: f64| -> Option<(f64, f64)> {
                        env.vars.insert(k.clone(), Val { v: vec![x], ..a.clone() });
                        let (l, rr) = same_turns(env.eval(lhs).ok()?, env.eval(rhs).ok()?);
                        Some((l.x(), rr.x()))
                    };
                    let (l, rr) = sides(*x)?;
                    let s = [*x, a.x(), b.x()].iter().filter_map(|&t| sides(t)).fold(0.0f64, |m, (p, q)| if p.is_finite() && q.is_finite() { m.max(p.abs()).max(q.abs()) } else { m });
                    Some(if s > 0.0 { (l - rr).abs() / s } else { 0.0 })
                });
                match saved { Some(v) => { env.vars.insert(k.clone(), v); } None => { env.vars.remove(&k); } }
                let x = match root {
                    Ok((x, how)) => {
                        use crate::solve::Found;
                        if how == Found::Touch { o.warn = "The equation only touches zero here (a double root): a small change in the inputs can move this root or remove it.".into(); }
                        let n = format!("{evals} evaluation{}", if evals == 1 { "" } else { "s" });
                        let agree = rel_text(agree.unwrap_or(f64::NAN), "their");
                        o.status = match how {
                            Found::Exact => format!("Found exactly at a point of the scan, after {n}: the two sides agree {agree}."),
                            Found::Brent => format!("Converged: the two sides agree {agree}, after {n} (a scan of 201 points for a change of sign, then Brent's method)."),
                            Found::Touch => format!("Found where the equation touches zero: the two sides agree {agree}, after {n} (a scan of 201 points, then the least difference refined)."),
                        };
                        x
                    }
                    Err(msg) => { if let Some(e) = first_err.filter(|_| !msg.contains("pole") && !msg.contains("jumps")) { return Err(e); } let (lt, ..) = show_val(&a, "", f); let (ht, ..) = show_val(&b, "", f); return fail(match msg.split_once(": ") { Some((head, why)) => format!("{head} between {lt} and {ht}: {why}."), None => format!("{msg} between {lt} and {ht}.") }, (lo.at.0, hi.at.1)); }
                };
                let v = Val { v: vec![x], ..a.clone() };
                set_result(&mut o, &v, r, f);
                o.result_tex = format!("\\Rightarrow\\; {} = {}", latex::name(var), o.result_tex);
                env.exprs.remove(&k);
                env.vars.insert(k, v);
                known.push(var.clone());
            }
            Stmt::SolveSys { eqs, vars } => {
                let n = vars.len();
                if eqs.len() != n { return fail(format!("{} equation{} for {} unknown{}: give as many equations as unknowns.", eqs.len(), if eqs.len() == 1 { "" } else { "s" }, n, if n == 1 { "" } else { "s" }), (eqs[0].0.at.0, vars[n - 1].1.at.1)); }
                if n > 20 { return fail("At most 20 equations can be solved together.", vars[20].1.at); }
                // The guesses give each unknown its starting value and its unit.
                let mut g = vec![];
                for (_, e) in vars { let v = env.eval(e)?.one(); real(&v, "A starting guess", e.at)?; if v.many() { return fail("A starting guess is one value.", e.at); } g.push(v); }
                let keys: Vec<String> = vars.iter().map(|v| canon(&v.0)).collect();
                let saved: Vec<Option<Val>> = keys.iter().map(|k| env.vars.get(k).cloned()).collect();
                let restore = |env: &mut Env| for (k, s) in keys.iter().zip(&saved) { match s { Some(v) => { env.vars.insert(k.clone(), v.clone()); } None => { env.vars.remove(k); } } };
                // Each equation as left − right. It is measured against the size of its terms (the larger side, or
                // how strongly it moves with the unknowns), so equations in different units weigh alike and an
                // equation of small quantities is not held to one SI unit.
                let residual = |env: &mut Env, x: &[f64]| -> R<(Vec<f64>, Vec<f64>)> {
                    for (i, k) in keys.iter().enumerate() { env.vars.insert(k.clone(), Val { v: vec![x[i]], ..g[i].clone() }); }
                    let (mut d, mut size) = (vec![0.0; n], vec![0.0; n]);
                    for (i, (a, b)) in eqs.iter().enumerate() {
                        let (l, rr) = (env.eval(a)?, env.eval(b)?);
                        real(&l, "solve", a.at)?;
                        real(&rr, "solve", b.at)?;
                        if l.many() || rr.many() { return fail("Each equation is between single values.", (a.at.0, b.at.1)); }
                        same_or(&l, &rr, "compare", (a.at.0, b.at.1))?;
                        let (l, rr) = same_turns(l, rr);
                        d[i] = l.x() - rr.x();
                        size[i] = l.x().abs().max(rr.x().abs());
                    }
                    Ok((d, size))
                };
                let nf = || Error { msg: "No solution found from these guesses: try others closer to the answer.".into(), at: (eqs[0].0.at.0, vars[n - 1].1.at.1) };
                let rel = |d: &[f64], size: &[f64], term: &[f64]| d.iter().enumerate().fold(0.0f64, |m, (i, v)| {
                    let s = size[i].max(term[i]);
                    m.max(if s > 0.0 && s.is_finite() { v.abs() / s } else { v.abs() })
                });
                let mut x: Vec<f64> = g.iter().map(|v| v.x()).collect();
                let (mut steps, mut last) = (0usize, f64::NAN);
                let res: R<Vec<f64>> = (|| {
                    let (mut d, mut size) = residual(env, &x)?;
                    let mut term = vec![0.0; n];
                    for step in 0..200 {
                        steps = step;
                        // The Jacobian by forward differences, each unknown relative to its size (so MPa beside mm²
                        // or a strain stays well conditioned); a step of √ε, larger if that moves nothing.
                        let cs: Vec<f64> = (0..n).map(|j| if x[j] != 0.0 { x[j].abs() } else if g[j].x() != 0.0 { g[j].x().abs() } else { 1.0 }).collect();
                        let mut jac = vec![vec![0.0; n]; n];
                        for j in 0..n {
                            for h in [1.5e-8, 1e-5, 1e-2].map(|e| e * cs[j]) {
                                let mut xh = x.clone();
                                xh[j] += h;
                                let (dh, _) = residual(env, &xh)?;
                                for i in 0..n { jac[i][j] = (dh[i] - d[i]) / h * cs[j]; }
                                if (0..n).any(|i| jac[i][j] != 0.0) { break; }
                            }
                        }
                        for i in 0..n { term[i] = jac[i].iter().map(|v| v.abs()).sum(); }
                        let m = rel(&d, &size, &term);
                        last = m;
                        if m < 1e-12 { return Ok(x.clone()); }
                        // Each row divided by its size, then a Newton step, halved until it does better.
                        let s: Vec<f64> = (0..n).map(|i| { let s = size[i].max(term[i]); if s > 0.0 && s.is_finite() { s } else { 1.0 } }).collect();
                        let a = jac.iter().zip(&s).map(|(r, s)| r.iter().map(|v| v / s).collect()).collect();
                        // Singular at the guess: the equations do not fix the unknowns. Later on the way: no solution there.
                        let Some(dy) = crate::solve::linear(a, d.iter().zip(&s).map(|(v, s)| -v / s).collect()) else {
                            return Err(if step == 0 { Error { msg: "The equations do not fix every unknown here (they are not independent at this point): check that each unknown appears, or try other guesses.".into(), at: (eqs[0].0.at.0, eqs[n - 1].1.at.1) } } else { nf() });
                        };
                        let mut lam = 1.0;
                        loop {
                            let xn: Vec<f64> = x.iter().zip(dy.iter().zip(&cs)).map(|(a, (d, c))| a + lam * d * c).collect();
                            match residual(env, &xn) {
                                Ok((dn, sn)) if dn.iter().all(|v| v.is_finite()) && (rel(&dn, &sn, &term) < m || lam < 1e-4) => {
                                    let small = dy.iter().all(|v| (lam * v).abs() <= 1e-14);
                                    (x, d, size) = (xn, dn, sn);
                                    last = rel(&d, &size, &term);
                                    if small && last < 1e-9 { steps += 1; return Ok(x.clone()); }
                                    break;
                                }
                                _ if lam < 1e-4 => return Err(nf()),
                                _ => lam /= 2.0,
                            }
                        }
                    }
                    steps = 200;
                    last = rel(&d, &size, &term);
                    if last < 1e-9 { Ok(x.clone()) } else { Err(nf()) }
                })();
                let x = match res { Ok(x) => x, Err(e) => { restore(env); return Err(e); } };
                let (mut texts, mut texes) = (vec![], vec![]);
                for (i, (name, _)) in vars.iter().enumerate() {
                    let v = Val { v: vec![x[i]], ..g[i].clone() };
                    let (t, tx, value, unit) = show_val(&v, "", f);
                    texts.push(format!("{} = {t}", canon(name)));
                    texes.push(format!("{} = {tx}", latex::name(name)));
                    o.defs.push(VarOut { name: keys[i].clone(), tex: latex::name(name), value, unit: unit.clone(), id: r.id });
                    if !unit.is_empty() { env.shown.insert(keys[i].clone(), unit); }
                    env.exprs.remove(&keys[i]);
                    env.vars.insert(keys[i].clone(), v);
                    known.push(name.clone());
                }
                o.name = keys[0].clone();
                o.result = texts.join(", ");
                o.result_tex = format!("\\Rightarrow\\; {}", texes.join(",\\; "));
                o.status = if steps == 0 { format!("The guesses already meet every equation {}.", rel_text(last, "its")) } else { format!("Converged after {steps} Newton step{} from the guesses: each equation is met {}. Other guesses may lead to another solution.", if steps == 1 { "" } else { "s" }, rel_text(last, "its")) };
            }
            Stmt::Optimize { max, f: obj, vars, range, cons } => {
                let (sgn, word) = if *max { (-1.0, "max") } else { (1.0, "min") };
                // The objective is one real value, in the same unit wherever it is worked out.
                let one = |v: &Val, at: Span| -> R<()> { real(v, "The value to make least or greatest", at)?; if v.many() { return fail("The value to make least or greatest is one value, not a vector: pick an entry, or use max or sum of it.", at); } Ok(()) };
                let (keys, guess, lohi): (Vec<String>, Vec<Val>, Option<(Val, Val)>) = if let Some((var, lo, hi)) = range {
                    let (a, b) = (env.eval(lo)?, env.eval(hi)?);
                    real(&a, "A range", lo.at)?;
                    real(&b, "A range", hi.at)?;
                    let (a, b) = same_turns(a, b);
                same_or(&a, &b, "use", hi.at)?;
                    if a.many() || b.many() { return fail("A range is between two single values.", (lo.at.0, hi.at.1)); }
                    if !(b.x() - a.x()).is_finite() || a.x() == b.x() { return fail("The range must be two different finite values.", (lo.at.0, hi.at.1)); }
                    (vec![canon(var)], vec![a.clone()], Some((a, b)))
                } else {
                    if vars.len() > 20 { return fail("At most 20 variables can be varied together.", vars[20].1.at); }
                    let mut g = vec![];
                    for (_, e) in vars {
                        let v = env.eval(e)?.one();
                        real(&v, "A starting guess", e.at)?;
                        if v.many() { return fail("A starting guess is one value.", e.at); }
                        if !v.x().is_finite() { return fail("A starting guess is a finite value.", e.at); }
                        g.push(v);
                    }
                    (vars.iter().map(|v| canon(&v.0)).collect(), g, None)
                };
                let names: Vec<&String> = vars.iter().map(|v| &v.0).chain(range.iter().map(|r| &r.0)).collect();
                let saved: Vec<Option<Val>> = keys.iter().map(|k| env.vars.get(k).cloned()).collect();
                let restore = |env: &mut Env| for (k, s) in keys.iter().zip(&saved) { match s { Some(v) => { env.vars.insert(k.clone(), v.clone()); } None => { env.vars.remove(k); } } };
                let put = |env: &mut Env, x: &[f64]| for (i, k) in keys.iter().enumerate() { env.vars.insert(k.clone(), Val { v: vec![x[i]], ..guess[i].clone() }); };
                let at_all = (obj.at.0, cons.last().map(|c| c.2.at.1).or(range.as_ref().map(|r| r.2.at.1)).or(vars.last().map(|v| v.1.at.1)).unwrap_or(obj.at.1));
                let mut first_err: Option<Error> = None;
                // Each constraint's size at the guesses (for its scale and for naming the limits that hold).
                let mut size: Vec<f64> = vec![];
                // At most 100 000 evaluations, with the integrals inside sharing one budget.
                let (mut calls, mut over) = (0u32, false);
                let (res, spent) = crate::calculus::shared(|| -> R<Vec<f64>> {
                    if let Some((a, b)) = &lohi {
                        let mut fx = |x: f64| -> Option<f64> {
                            put(env, &[x]);
                            match env.eval(obj).and_then(|v| { one(&v, obj.at)?; Ok(v) }) { Ok(v) => Some(sgn * v.x()), Err(e) => { if first_err.is_none() { first_err = Some(e); } None } }
                        };
                        return match crate::optim::min_range(&mut fx, a.x().min(b.x()), a.x().max(b.x())) {
                            Ok(x) => Ok(vec![x]),
                            Err(crate::optim::Fail::Pole(x)) => fail(format!("There is no {}: the value {} without limit near {} = {}.", if *max { "greatest value" } else { "least value" }, if *max { "grows" } else { "falls" }, canon(&keys[0]), show_val(&Val { v: vec![x], ..a.clone() }, "", f).0), obj.at),
                            Err(_) => Err(first_err.take().unwrap_or_else(|| Error { msg: "The value cannot be worked out anywhere in the range.".into(), at: obj.at })),
                        };
                    }
                    // At the guesses, every part is worked out strictly, so a mismatch of units is reported as such.
                    let x0: Vec<f64> = guess.iter().map(|g| g.x()).collect();
                    put(env, &x0);
                    let f0 = env.eval(obj)?;
                    one(&f0, obj.at)?;
                    for (l, op, r) in cons {
                        let (a, b) = (env.eval(l)?, env.eval(r)?);
                        for (v, e) in [(&a, l), (&b, r)] { real(v, "A constraint", e.at)?; if v.many() { return fail("Each side of a constraint is one value: write one constraint per entry.", e.at); } }
                        same_or(&a, &b, "compare", (l.at.0, r.at.1))?;
                        if gauge(&a) != gauge(&b) { return fail("Compare a gauge pressure with a gauge pressure (such as 10 barg), or convert it first with to_abs(p, p_atm).", (l.at.0, r.at.1)); }
                        if a.abs != b.abs && *op != "=" && *op != "==" { return fail("Compare a temperature with a temperature (both in °C, or both differences).", (l.at.0, r.at.1)); }
                    }
                    // Each variable over the size of its guess; a guess of zero over its unit (0 MPa: 1 MPa), else 1 in SI.
                    let mut cs: Vec<f64> = x0.iter().zip(vars).map(|(x, (_, e))| if *x != 0.0 { x.abs() } else {
                        match &e.e { E::Num(_, Some(u)) if u.factor > 0.0 && u.factor.is_finite() => u.factor, _ => 1.0 }
                    }).collect();
                    // Each constraint is left − right (≤ 0, or = 0) over its size at the guesses: the larger side, or how
                    // much it moves when the variables move by their scales (x − y <= 0 m from x = y), else 1 in SI.
                    let side = |env: &mut Env, x: &[f64], i: usize| -> Option<(f64, f64)> {
                        put(env, x);
                        let (l, _, r) = &cons[i];
                        let (a, b) = (env.eval(l).ok()?, env.eval(r).ok()?);
                        if a.cx() || b.cx() || a.many() || b.many() { return None; }
                        Some((a.x(), b.x()))
                    };
                    for i in 0..cons.len() {
                        let (a, b) = side(env, &x0, i).unwrap_or((0.0, 0.0));
                        let mut s = a.abs().max(b.abs());
                        for j in 0..x0.len() {
                            let mut xh = x0.clone();
                            xh[j] += 0.01 * cs[j];
                            if let Some((ah, bh)) = side(env, &xh, i) { let m = ((ah - bh) - (a - b)).abs() / 0.01; if m.is_finite() { s = s.max(m); } }
                        }
                        size.push(if s > 0.0 && s.is_finite() { s } else { 1.0 });
                    }
                    let eq: Vec<bool> = cons.iter().map(|c| matches!(c.1, "=" | "==")).collect();
                    let ge: Vec<bool> = cons.iter().map(|c| matches!(c.1, ">=" | ">")).collect();
                    let strict: Vec<bool> = cons.iter().map(|c| matches!(c.1, "<" | ">")).collect();
                    let (mut x, cs0) = (x0.clone(), cs.clone());
                    for pass in 0..3 {
                        let found = {
                            // An inequality is kept a billionth of its sides (and 1e-13 of its size) inside, so a check
                            // of it at the optimum passes.
                            let mut prob = |z: &[f64]| -> Option<(f64, Vec<f64>)> {
                                calls += 1;
                                if calls > 100_000 { over = true; return None; }
                                let x: Vec<f64> = z.iter().zip(&cs).map(|(z, c)| z * c).collect();
                                put(env, &x);
                                let r: R<(f64, Vec<f64>)> = (|| {
                                    let v = env.eval(obj)?;
                                    one(&v, obj.at)?;
                                    let mut c = vec![];
                                    for (i, (l, _, r)) in cons.iter().enumerate() {
                                        let (a, b) = (env.eval(l)?, env.eval(r)?);
                                        if a.cx() || b.cx() || a.many() || b.many() { return fail("A constraint has no real value here.", (l.at.0, r.at.1)); }
                                        let margin = if eq[i] { 0.0 } else { 1e-9 * a.x().abs().max(b.x().abs()) + 1e-13 * size[i] };
                                        c.push((if ge[i] { b.x() - a.x() } else { a.x() - b.x() } + margin) / size[i]);
                                    }
                                    Ok((sgn * v.x(), c))
                                })();
                                match r { Ok(v) => Some(v), Err(e) => { if first_err.is_none() { first_err = Some(e); } None } }
                            };
                            let z0: Vec<f64> = x.iter().zip(&cs).map(|(x, c)| x / c).collect();
                            crate::optim::min_from(&mut prob, &z0, &eq)
                        };
                        match found {
                            Ok(z) => x = z.iter().zip(&cs).map(|(z, c)| z * c).collect(),
                            Err(crate::optim::Fail::Unbounded) => return fail(format!("There is no {}: the value {} without limit. Add constraints that bound the variables, such as x >= 0 m or x <= 2 m.", if *max { "greatest value" } else { "least value" }, if *max { "grows" } else { "falls" }), at_all),
                            Err(crate::optim::Fail::Infeasible(v)) => return fail(format!("The constraints cannot all be met near these guesses (the nearest point found misses one by {} % of its size): check that they agree, or try other guesses.", if v < 0.1 { format!("{:.1e}", v * 100.0) } else { format!("{:.1}", v * 100.0) }), at_all),
                            Err(crate::optim::Fail::Unsettled) => return fail("The search does not settle: the constraints may leave almost no room (meeting at a single point), or the value may have no least value near these guesses. Check the constraints, or try other guesses.", at_all),
                            Err(_) => return Err(first_err.take().unwrap_or_else(|| Error { msg: "The value cannot be worked out at these guesses.".into(), at: obj.at })),
                        }
                        // Far from the scales it started from (a guess of zero, or of the wrong size): again, scaled by the
                        // answer, for its full accuracy.
                        let off = x.iter().zip(&cs).any(|(x, c)| { let q = x.abs() / c; q > 30.0 || (q > 1e-10 && q < 0.03) });
                        if !off || pass == 2 { break; }
                        cs = x.iter().zip(&cs).map(|(x, c)| if x.abs() > 1e-10 * c { x.abs() } else { *c }).collect();
                    }
                    // A variable within a millionth of its scale of zero is 0 (a bound at zero, y >= 0 m, is met exactly),
                    // where zero meets every constraint and the value is no worse.
                    let near: Vec<usize> = (0..x.len()).filter(|&j| x[j] != 0.0 && x[j].abs() <= 1e-6 * cs0[j]).collect();
                    if !near.is_empty() {
                        let mut y = x.clone();
                        for &j in &near { y[j] = 0.0; }
                        let mut raw = |x: &[f64]| -> Option<(f64, bool)> {
                            put(env, x);
                            let v = env.eval(obj).ok()?;
                            let mut ok = true;
                            for i in 0..cons.len() {
                                let (a, b) = side(env, x, i)?;
                                let d = if ge[i] { b - a } else { a - b };
                                ok &= if eq[i] { d.abs() <= 1e-12 * size[i] } else if strict[i] { d < 0.0 } else { d <= 0.0 };
                            }
                            Some((sgn * v.x(), ok && v.x().is_finite()))
                        };
                        // From a point that misses a constraint by round-off, zero may cost that round-off.
                        if let (Some((fx, okx)), Some((fy, true))) = (raw(&x), raw(&y)) {
                            if fy <= fx + if okx { 1e-14 } else { 1e-9 } * fx.abs().max(f0.x().abs()).max(1e-300) { x = y; }
                        }
                    }
                    Ok(x)
                });
                let res = if over || spent { fail(format!("{}: this is too much work (more than 100 000 evaluations, or two million inside its integrals): try guesses closer to the answer, or fewer variables.", if *max { "maximize" } else { "minimize" }), at_all) } else { res };
                let x = match res { Ok(x) => x, Err(e) => { restore(env); return Err(e); } };
                put(env, &x);
                let best = match env.eval(obj) { Ok(v) => v, Err(e) => { restore(env); return Err(e); } };
                // Which inequality constraints hold the optimum (their sides equal to a millionth of their size).
                let mut limits = vec![];
                for (i, (l, op, r)) in cons.iter().enumerate().filter(|c| !matches!(c.1 .1, "=" | "==")) {
                    if let (Ok(a), Ok(b)) = (env.eval(l), env.eval(r)) {
                        if (a.x() - b.x()).abs() <= 1e-6 * a.x().abs().max(b.x().abs()).max(size.get(i).copied().unwrap_or(0.0)).max(1e-300) {
                            let sym = match *op { "<=" | "<" => "\\le", _ => "\\ge" };
                            limits.push((code.chars().skip(l.at.0).take(r.at.1.saturating_sub(l.at.0)).collect::<String>(), format!("{} {sym} {}", latex::node(l), latex::node(r))));
                        }
                    }
                }
                let (mut texts, mut texes) = (vec![], vec![]);
                for (i, name) in names.iter().enumerate() {
                    let v = Val { v: vec![x[i]], ..guess[i].clone() };
                    let (t, tx, value, unit) = show_val(&v, "", f);
                    texts.push(format!("{} = {t}", canon(name)));
                    texes.push(format!("{} = {tx}", latex::name(name)));
                    o.defs.push(VarOut { name: keys[i].clone(), tex: latex::name(name), value, unit: unit.clone(), id: r.id });
                    if !unit.is_empty() { env.shown.insert(keys[i].clone(), unit); }
                    env.exprs.remove(&keys[i]);
                    env.vars.insert(keys[i].clone(), v);
                    known.push(name.to_string());
                }
                let (bt, btx, _, _) = show_val(&best, &r.unit, f);
                o.name = keys[0].clone();
                o.result = format!("{}; {word} = {bt}{}", texts.join(", "), if limits.is_empty() { String::new() } else { format!(", limited by {}", limits.iter().map(|l| l.0.trim().to_string()).collect::<Vec<_>>().join(" and ")) });
                o.result_tex = format!("\\Rightarrow\\; {};\\quad \\{word} = {btx}{}", texes.join(",\\; "), if limits.is_empty() { String::new() } else { format!("\\quad \\text{{limited by }} {}", limits.iter().map(|l| l.1.clone()).collect::<Vec<_>>().join(",\\; ")) });
                // How it ended: over a whole range, or a local optimum near the guesses with its constraints met to so much.
                let word2 = if *max { "greatest" } else { "least" };
                o.status = if lohi.is_some() {
                    format!("The {word2} value over the whole range: a scan of 201 points, then Brent's method. A {} narrower than a 200th of the range could be missed.", if *max { "peak" } else { "dip" })
                } else {
                    let mut worst = 0.0f64;
                    for (i, (l, op, rr)) in cons.iter().enumerate() {
                        if let (Ok(a), Ok(b)) = (env.eval(l), env.eval(rr)) {
                            let d = match *op { "<=" | "<" => a.x() - b.x(), ">=" | ">" => b.x() - a.x(), _ => (a.x() - b.x()).abs() };
                            worst = worst.max(d.max(0.0) / size.get(i).copied().filter(|s| *s > 0.0).unwrap_or_else(|| a.x().abs().max(b.x().abs()).max(1e-300)));
                        }
                    }
                    if cons.is_empty() { format!("A local {word2} value near the guesses (quasi-Newton steps). Other guesses may find a better one.") }
                    else { format!("A local {word2} value near the guesses (augmented Lagrangian with quasi-Newton steps): every constraint is met{}. Other guesses may find a better one.", if worst > 0.0 { format!(" {}", rel_text(worst, "its")) } else { String::new() }) }
                };
                // At an end of the range: the value still falls (or grows) beyond it.
                if let Some((a, b)) = &lohi {
                    if x[0] == a.x() || x[0] == b.x() {
                        o.warn = format!("The {} value is at the end of the range ({} = {}): it may go on {} beyond it, so widen the range if {} may go further.", if *max { "greatest" } else { "least" }, canon(names[0]), show_val(&Val { v: vec![x[0]], ..a.clone() }, "", f).0, if *max { "growing" } else { "falling" }, canon(names[0]));
                    }
                }
            }
            Stmt::Study { outs, var, lo, next, hi } => {
                let k = canon(var);
                let Some(sheet) = env.sheet.clone() else { return fail("A study is not worked out inside another study's lines.", (0, code.chars().count())) };
                let Some(cur) = env.vars.get(&k).cloned() else { return fail(format!("{} is not defined above: a study varies an input set on a line above it, such as {var} = 120 m^3/h.", show(&k)), lo.at) };
                if cur.many() || cur.logic { return fail(format!("{} is a list or a condition: a study varies a single input, such as {var} = 120 m^3/h.", show(&k)), lo.at); }
                let span = (lo.at.0, hi.as_ref().or(next.as_ref()).unwrap_or(lo).at.1);
                let vals = match (next, hi) {
                    (Some(_), Some(h)) => range_vals(env, lo, next.as_ref(), h)?,
                    (None, Some(h)) => {
                        let (a, b) = (env.eval(lo)?, env.eval(h)?);
                        real(&a, "A study's range", lo.at)?;
                        real(&b, "A study's range", h.at)?;
                        if a.many() || b.many() { return fail("A study's range goes between single values.", span); }
                        let (a, b) = same_turns(a, b);
                        same_or(&a, &b, "use", h.at)?;
                        Val { abs: a.abs, ..Val::vector((0..11).map(|i| a.x() + (b.x() - a.x()) * i as f64 / 10.0).collect(), a.dim) }
                    }
                    _ => env.eval(lo)?,
                };
                real(&vals, "A study's values", span)?;
                if vals.mat() { return fail("A study's values are a list, such as [50, 100, 150] m^3/h.", span); }
                if vals.v.len() > 101 { return fail("A study takes at most 101 values.", span); }
                if !units::same(&vals.dim, &cur.dim) || vals.abs != cur.abs { return fail(format!("{} is in {}; these values are {}.", show(&k), dim_name(&cur.dim), dim_name(&vals.dim)), span); }
                let held = |x: f64| Val { v: vec![x], dim: vals.dim, abs: vals.abs, w: cur.w, ..Default::default() };
                let mut rows: Vec<(Vec<R<Val>>, Option<String>)> = vec![];
                for x in &vals.v {
                    let (res, late, used, failed) = rework(&sheet, env.at, f, (k.clone(), held(*x)), env, outs);
                    if late != 0 { env.late = late; return fail("Time up.", span); }
                    if !used { return fail(format!("{} is not set by a line {var} = … above (it comes from a table, a program or a solve): a study varies an input written that way.", show(&k)), lo.at); }
                    rows.push((res, failed));
                }
                // A column per value: the input in the unit it is shown in, each result in its own (from its first value).
                let text = |e: &Node| code.chars().skip(e.at.0).take(e.at.1 - e.at.0).collect::<String>().trim().to_string();
                // A condition shows as true or false; a number in the column's unit.
                let column = |name: String, tex: String, want: String, cells: Vec<Option<Val>>| {
                    let unit = cells.iter().flatten().next().map(|v| show_val(v, &want, f).3).unwrap_or_default();
                    // The values at full precision in the column's unit, for spreadsheet files.
                    let nums = cells.iter().map(|c| c.as_ref().filter(|v| !v.logic && !v.cx()).map(|v| { let (k, off, _) = units::display(v.x(), &shown_dim(v), v.abs, &unit, f.us); (v.x() - off) / k }).unwrap_or(f64::NAN)).collect();
                    ColOut { name, tex, unit: unit.clone(), cells: cells.iter().map(|c| c.as_ref().map(|v| if v.logic { show_val(v, "", f).0 } else { show_val(v, &unit, f).2 }).unwrap_or_else(|| "—".into())).collect(), nums, ..Default::default() }
                };
                let mut cols = vec![column(var.clone(), latex::name(var), env.shown.get(&k).cloned().unwrap_or_default(), vals.v.iter().map(|x| Some(held(*x))).collect())];
                let mut first_err: Option<String> = None;
                for (j, e) in outs.iter().enumerate() {
                    let want = match &e.e { E::Var(n) => env.shown.get(&canon(n)).cloned().unwrap_or_default(), _ => String::new() };
                    let at = |i: usize| show_val(&held(vals.v[i]), &cols[0].unit, f).0;
                    let mut first: Option<(Dim, bool, bool)> = None;
                    let cells = rows.iter().enumerate().map(|(i, (r, failed))| match &r[j] {
                        Ok(v) if !v.many() && !v.mat() => {
                            // One column, one kind of quantity: a value in other units (a result that changes its unit with
                            // the input) is left out and said.
                            let kind = (v.dim, v.abs, v.logic);
                            if *first.get_or_insert(kind) == kind { Some(v.clone().one()) } else { first_err.get_or_insert_with(|| format!("At {} = {}: {} is in {}, not {} as above.", show(&k), at(i), text(e), dim_name(&v.dim), dim_name(&first.unwrap().0))); None }
                        }
                        Ok(_) => { first_err.get_or_insert_with(|| format!("{} is not a single value.", text(e))); None }
                        Err(er) => { first_err.get_or_insert_with(|| format!("At {} = {}: {}", show(&k), at(i), failed.as_ref().filter(|_| er.msg.contains("not defined")).unwrap_or(&er.msg))); None }
                    }).collect();
                    cols.push(column(text(e), latex::node(e), want, cells));
                }
                if let Some(m) = first_err { o.warn = m; }
                o.table = Some(TableOut { rows: vals.v.len(), cols, source: String::new() });
            }
            Stmt::Contour { z, x, y } => {
                // A grid of 41 × 41 points: fine enough for smooth lines, quick enough to redraw on every edit.
                let n = 41;
                let mut axes = vec![];
                for (v, lo, hi) in [x, y] {
                    let (a, b) = (env.eval(lo)?, env.eval(hi)?);
                    real(&a, "A contour range", lo.at)?;
                    real(&b, "A contour range", hi.at)?;
                    if a.many() || b.many() { return fail("A contour range goes between single values.", (lo.at.0, hi.at.1)); }
                    let (a, b) = same_turns(a, b);
                same_or(&a, &b, "use", hi.at)?;
                    if !(b.x() - a.x()).is_finite() || a.x() == b.x() { return fail("Each contour range must be two different finite values.", (lo.at.0, hi.at.1)); }
                    axes.push((canon(v), a, b));
                }
                if axes[0].0 == axes[1].0 { return fail(format!("A contour varies two different inputs: {} is both.", show(&axes[0].0)), y.1.at); }
                let grid = |a: &Val, b: &Val| (0..n).map(|i| a.x() + (b.x() - a.x()) * i as f64 / (n - 1) as f64).collect::<Vec<f64>>();
                let (gx, gy) = (grid(&axes[0].1, &axes[0].2), grid(&axes[1].1, &axes[1].2));
                let saved: Vec<Option<Val>> = axes.iter().map(|a| env.vars.get(&a.0).cloned()).collect();
                let (mut zs, mut zdim, mut res, mut first_err) = (Vec::with_capacity(n * n), None::<(Dim, bool)>, Ok(()), None);
                'grid: for yv in &gy {
                    for xv in &gx {
                        env.vars.insert(axes[0].0.clone(), Val { v: vec![*xv], ..axes[0].1.clone() });
                        env.vars.insert(axes[1].0.clone(), Val { v: vec![*yv], ..axes[1].1.clone() });
                        match env.eval(z) {
                            Ok(v) if v.cx() => { res = fail("A contour shows real values: contour abs(z) or arg(z).", z.at); break 'grid; }
                            Ok(v) if v.many() || v.mat() => { res = fail("A contour shows a single value at each point.", z.at); break 'grid; }
                            Ok(v) => {
                                if let Some((d, _)) = &zdim { if !units::same(d, &v.dim) { res = fail("The value changes its units across the grid.", z.at); break 'grid; } } else { zdim = Some((shown_dim(&v), v.abs)); }
                                zs.push(v.x());
                            }
                            Err(e) => { first_err.get_or_insert(e); zs.push(f64::NAN); }
                        }
                        if env.late != 0 { break 'grid; }
                    }
                }
                for (a, v) in axes.iter().zip(saved) { match v { Some(v) => { env.vars.insert(a.0.clone(), v); } None => { env.vars.remove(&a.0); } } }
                res?;
                if env.late != 0 { return fail("Time up.", z.at); }
                let Some((d, abs)) = zdim else { return match first_err { Some(e) => Err(e), None => fail("The value has no points in the ranges.", z.at) } };
                // Each axis in the unit its range was given in; the value in its own unit.
                let mut c = ContourOut { zlabel: latex::plain(z), ..Default::default() };
                let shown = |a: &Val, g: &[f64]| { let (_, _, _, u) = show_val(a, "", f); let (k, off, _) = units::display(a.x(), &shown_dim(a), a.abs, &u, f.us); (g.iter().map(|x| (x - off) / k).collect::<Vec<f64>>(), u) };
                (c.xs, c.xunit) = shown(&axes[0].1, &gx);
                (c.ys, c.yunit) = shown(&axes[1].1, &gy);
                (c.xlabel, c.ylabel) = (show(&x.0), show(&y.0));
                let big = zs.iter().copied().filter(|v| v.is_finite()).fold(0.0f64, |m, v| m.max(v.abs()));
                let (zk, zo, zl) = units::display(big, &d, abs, &r.unit, f.us);
                c.z = zs.iter().map(|v| (v - zo) / zk).collect();
                c.zunit = zl;
                // The least and greatest values, where they are.
                let fin = || c.z.iter().enumerate().filter(|(_, v)| v.is_finite());
                let (lo, hi) = (fin().min_by(|a, b| a.1.total_cmp(b.1)).unwrap(), fin().max_by(|a, b| a.1.total_cmp(b.1)).unwrap());
                let vu = |v: f64, u: &str| { let t = fmt_val(v, f).0; if u.is_empty() { t } else { format!("{t} {u}") } };
                let at = |(i, v): (usize, &f64)| format!("{} at {} = {}, {} = {}", vu(*v, &c.zunit), c.xlabel, vu(c.xs[i % n], &c.xunit), c.ylabel, vu(c.ys[i / n], &c.yunit));
                c.caption = format!("Least {}; greatest {}.", at(lo), at(hi));
                c.levels = crate::contour::levels(*lo.1, *hi.1, 10);
                c.lines = c.levels.iter().map(|l| crate::contour::lines(&c.xs, &c.ys, &c.z, *l)).collect();
                let gaps = c.z.iter().filter(|v| !v.is_finite()).count();
                if gaps > 0 { o.warn = format!("The value cannot be worked out at {gaps} of the {} points{}; those are left blank.", n * n, first_err.map(|e| format!(" ({})", e.msg.trim_end_matches('.'))).unwrap_or_default()); }
                o.contour = Some(c);
            }
            Stmt::Plot { ys, var, lo, hi, log } => {
                let (a, b) = (env.eval(lo)?, env.eval(hi)?);
                real(&a, "A plot range", lo.at)?;
                real(&b, "A plot range", hi.at)?;
                let (a, b) = same_turns(a, b);
                same_or(&a, &b, "use", hi.at)?;
                if !(b.x() - a.x()).is_finite() || a.x() == b.x() { return fail("The plot range must be two different finite values.", (lo.at.0, hi.at.1)); }
                let k = canon(var);
                let saved = env.vars.get(&k).cloned();
                let n = 121;
                if *log && (a.x() <= 0.0 || b.x() <= 0.0 || a.abs) { return fail("A log scale needs a range above zero, such as 10 Hz .. 100 kHz.", (lo.at.0, hi.at.1)); }
                // A log scale spaces the points evenly in decades: as many per decade over 10 Hz .. 100 kHz as 0 .. 10 gets on a line.
                let xs: Vec<f64> = (0..n).map(|i| { let t = i as f64 / (n - 1) as f64; if *log { a.x() * (b.x() / a.x()).powf(t) } else { a.x() + (b.x() - a.x()) * t } }).collect();
                let mut p = PlotOut { logx: *log, ..Default::default() };
                let (_, _, _, xu) = show_val(&a, "", f);
                let (xk, xo, _) = units::display(a.x(), &shown_dim(&a), a.abs, &xu, f.us);
                p.xs = xs.iter().map(|x| (x - xo) / xk).collect();
                p.xlabel = show(var);
                p.xunit = xu;
                let mut ydim: Option<(Dim, bool)> = None;
                let mut res = Ok(());
                // Each curve's angle tag as shown, so f (cycles) and ω (radians) on one plot share the axis' reading.
                let mut tags: Vec<i8> = vec![];
                for y in ys {
                    // Measured points: two vectors drawn as markers, the x values in the plot's own unit.
                    if let E::Call(fname, args) = &y.e {
                        if fname == "points" {
                            if args.len() != 2 { res = fail("points takes two vectors: points(Q_d, H_d).", y.at); break; }
                            let (px, py) = match (env.eval(&args[0]), env.eval(&args[1])) { (Ok(a), Ok(b)) => (a, b), (Err(e), _) | (_, Err(e)) => { res = Err(e); break; } };
                            if px.cx() || py.cx() || px.mat() || py.mat() || px.v.len() != py.v.len() { res = fail("points takes two real vectors of the same length.", y.at); break; }
                            if !units::same(&px.dim, &a.dim) { res = fail(format!("The points' x values are {}, the plot's x is {}.", dim_name(&px.dim), dim_name(&a.dim)), args[0].at); break; }
                            if let Some((d, _)) = &ydim { if !units::same(d, &py.dim) { res = fail("Every curve on a plot must have the same units.", y.at); break; } } else { ydim = Some((shown_dim(&py), py.abs)); }
                            p.series.push(Series { label: latex::plain(&args[1]), ys: py.v.clone(), xs: px.v.iter().map(|x| (x - xo) / xk).collect(), points: true });
                            tags.push(shown_dim(&py)[7]);
                            continue;
                        }
                    }
                    let mut vals = vec![];
                    let mut tag = 0;
                    for x in &xs {
                        env.vars.insert(k.clone(), Val { v: vec![*x], ..a.clone() });
                        match env.eval(y) {
                            Ok(v) if v.cx() => { res = fail("A plot shows real values: plot abs(z), db(z) or arg(z) (a Bode plot: add log after the range).", y.at); break; }
                            Ok(v) => {
                                if let Some((d, _)) = &ydim { if !units::same(d, &v.dim) { res = fail("Every curve on a plot must have the same units.", y.at); break; } } else { ydim = Some((shown_dim(&v), v.abs)); }
                                tag = shown_dim(&v)[7];
                                vals.push(if v.many() { f64::NAN } else { v.x() });
                            }
                            Err(_) => vals.push(f64::NAN),
                        }
                    }
                    if vals.iter().all(|v| v.is_nan()) { res = env.eval(y).map(|_| ()); if res.is_ok() { res = fail("This curve has no values in the range.", y.at); } }
                    p.series.push(Series { label: latex::plain(y), ys: vals, ..Default::default() });
                    tags.push(tag);
                    if res.is_err() { break; }
                }
                match saved { Some(v) => { env.vars.insert(k, v); } None => { env.vars.remove(&k); } }
                res?;
                if let Some((d, abs)) = ydim {
                    if units::same(&d, &[0, 0, -1, 0, 0, 0, 0, 0]) {
                        for (s, t) in p.series.iter_mut().zip(&tags) { if *t != d[7] { let c = (2.0 * std::f64::consts::PI).powi((d[7] - t) as i32); s.ys.iter_mut().for_each(|v| *v *= c); } }
                    }
                    let big = p.series.iter().flat_map(|s| s.ys.iter()).copied().filter(|v| v.is_finite()).fold(0.0f64, |m, v| m.max(v.abs()));
                    let (yk, yo, yl) = units::display(big, &d, abs, &r.unit, f.us);
                    for s in &mut p.series { for v in &mut s.ys { *v = (*v - yo) / yk; } }
                    p.yunit = yl;
                }
                o.plot = Some(p);
            }
            Stmt::Show { e } => {
                let v = env.eval(e)?;
                if subst { o.subst_tex = substituted(env, e, f); }
                set_result(&mut o, &v, r, f);
            }
        }
        Ok(())
    })();
    if let Err(mut e) = res {
        // An unknown that starts as a plain number (for x in 0 .. 5, for x = 1) takes no unit: say so where its units clash.
        if e.msg.ends_with("the units do not match.") {
            let plain = |n: &Node| matches!(&n.e, E::Num(_, None)) || matches!(&n.e, E::Neg(a) if matches!(a.e, E::Num(_, None)));
            let bare = match &st {
                Stmt::Solve { var, lo, hi, .. } | Stmt::Optimize { range: Some((var, lo, hi)), .. } if plain(lo) && plain(hi) => Some(format!("{var} has no unit: give its range the unit it needs, such as {var} in 0 m .. 5 m.")),
                Stmt::SolveSys { vars, .. } | Stmt::Optimize { vars, .. } => vars.iter().find(|v| plain(&v.1)).map(|v| format!("{} has no unit: give its guess the unit it needs, such as {} = 1 m.", v.0, v.0)),
                _ => None,
            };
            if let Some(h) = bare { e.msg = format!("{} {h}", e.msg); }
        }
        o.error = Some(ErrOut { msg: e.msg, from: e.at.0, to: e.at.1 });
        o.result.clear();
        o.result_tex.clear();
    }
    o
}

pub(super) fn set_result(o: &mut RegionOut, v: &Val, r: &Region, f: &Fmt) {
    let (t, x, val, unit) = show_val(v, &r.unit, f);
    if !r.unit.trim().is_empty() && !v.logic {
        // A gauge pressure is shown in a gauge unit, an absolute one in a plain unit (0.3.1).
        if let Ok(u) = units::parse(&r.unit) { if units::same(&u.dim, &v.dim) && units::same(&v.dim, &PRESS) && units::is_gauge(&u.text) != gauge(v) {
            let w = if gauge(v) { format!("This is a gauge pressure, so it is shown in {unit}, not {}: convert it with to_abs(p, p_atm) for an absolute pressure.", units::pretty(&r.unit)) } else { format!("This is an absolute pressure (or a difference), so it is shown in {unit}, not {}: convert it with to_gauge(p, p_atm) for a gauge pressure.", units::pretty(&r.unit)) };
            o.warn = if o.warn.is_empty() { w } else { format!("{} {w}", o.warn) };
        } }
        if let Ok(u) = units::parse(&r.unit) { if !units::same(&u.dim, &v.dim) { let w = format!("{} cannot show {}; shown in {}.", units::pretty(&r.unit), dim_name(&v.dim), if unit.is_empty() { "plain numbers".into() } else { unit.clone() }); o.warn = if o.warn.is_empty() { w } else { format!("{} {w}", o.warn) }; } }
        else if env_has_later_unit(&r.unit) { o.warn = format!("{} is a unit defined further down: move its line above this one.", r.unit); }
        else { o.warn = format!("“{}” is not a unit.", r.unit); }
    }
    o.result = t;
    o.result_tex = x;
    o.value = val;
    o.unit = unit;
    o.units = unit_choices(&v.dim, v.abs, v.nm);
    // The sheet's own units of this kind, in its unit menu.
    if !v.abs { for u in units::custom_like(&v.dim) { if !o.units.contains(&u) { o.units.push(u); } } }
}

/// Whether a cell has a unit or a name in it (5 %, 3 m, p_atm), so the column's unit does not apply to it again.
pub(super) fn has_unit(n: &Node) -> bool {
    match &n.e {
        E::Num(_, u) => u.is_some(),
        E::Unit(..) | E::Var(_) => true,
        E::Neg(a) | E::Group(a) | E::Im(_, a) => has_unit(a),
        E::Bin(_, a, b) => has_unit(a) || has_unit(b),
        E::Call(_, a) => a.iter().any(has_unit),
        E::Mat(_, rows) => rows.iter().flatten().any(has_unit),
        E::Index(a, i) => has_unit(a) || i.iter().any(has_unit),
    }
}

/// A table: typed columns become vectors (a cell without a unit takes the column's unit); formula
/// columns are worked out from the columns to their left and from names above, value by value.
pub(super) fn table(env: &mut Env, r: &Region, f: &Fmt, known: &mut Vec<String>, o: &mut RegionOut) {
    let d: TableData = serde_json::from_value(r.data.clone()).unwrap_or_default();
    let mut n = d.rows.iter().rposition(|row| row.iter().any(|c| !c.trim().is_empty())).map(|i| i + 1).unwrap_or(0);
    // A table of formulas only (results worked out from columns above) has as many rows as its first column has values.
    let all_formulas = n == 0 && !d.cols.is_empty() && d.cols.iter().all(|c| !c.formula.trim().is_empty());
    let mut t = TableOut { cols: vec![], rows: n, source: String::new() };
    let mut first_err: Option<String> = None;
    // Formulas that use no name (0.831, 35.71 + 273.15) are values typed in the wrong row: say so.
    let mut fixed: Vec<String> = vec![];
    for (j, c) in d.cols.iter().enumerate() {
        let name = c.name.trim();
        let mut co = ColOut { name: name.into(), tex: if name.is_empty() { String::new() } else { latex::name(name) }, unit: String::new(), formula: c.formula.clone(), cells: vec![String::new(); n], error: String::new(), nums: vec![] };
        let unit = if c.unit.trim().is_empty() { None } else { match units::parse(c.unit.trim()) { Ok(u) => Some(u), Err(e) => { co.error = e; None } } };
        let val: Result<Val, String> = if !c.formula.trim().is_empty() {
            let src = c.formula.trim().trim_start_matches('=');
            parse::statement(src, known).map_err(|e| e.msg).and_then(|st| match st { Stmt::Show { e } => {
                let mut used = vec![];
                names_in(&e, &mut used);
                let v = env.eval(&e).map_err(|e| e.msg);
                // A vector ([1, 2, 3]) fills the rows itself; only a single value is a value typed in the wrong row.
                if used.is_empty() && v.as_ref().is_ok_and(|v| !v.many()) { fixed.push(if name.is_empty() { format!("column {}", j + 1) } else { name.to_string() }); }
                v
            } _ => Err("A formula column holds an expression, such as rho*g*Q*H.".into()) })
                .map(|v| if v.vec || n == 0 { v } else { let (x, y) = v.at(0); Val { v: vec![x; n], im: if v.cx() { vec![y; n] } else { vec![] }, vec: true, ..v } })
        } else {
            let (mut vals, mut ims) = (Vec::with_capacity(n), Vec::with_capacity(n));
            let mut dim: Option<units::Dim> = None;
            let mut res = Ok(());
            let mut abs = false;
            for (i, row) in d.rows.iter().take(n).enumerate() {
                let cell = row.get(j).map(|x| x.trim()).unwrap_or("");
                if cell.is_empty() { vals.push(f64::NAN); ims.push(0.0); continue; }
                // The column's unit applies to a plain number: 5 in a % column is 5 %.
                let (v, bare) = match parse::statement(cell, known) { Ok(Stmt::Show { e }) => (env.eval(&e).map_err(|e| e.msg), !has_unit(&e)), Ok(_) => (Err("a cell holds a value".into()), false), Err(e) => (Err(e.msg), false) };
                let v = match (v, &unit) {
                    (Ok(v), Some(u)) if v.cx() && u.offset != 0.0 => Err(format!("{} cannot be complex.", dim_name(&u.dim))),
                    (Ok(v), Some(u)) if units::is_none(&v.dim) && (bare || !units::is_none(&u.dim)) => { let (x, y) = v.at(0); Ok(Val { v: vec![x * u.factor + u.offset], im: if v.cx() { vec![y * u.factor] } else { vec![] }, dim: u.dim, abs: u.offset != 0.0 || units::is_gauge(&u.text), ..Default::default() }) }
                    (v, _) => v,
                };
                match v {
                    Ok(v) if v.many() => { res = Err(format!("Row {}: a cell holds one value.", i + 1)); break; }
                    Ok(v) => {
                        if let Some(d0) = &dim { if !units::same(d0, &v.dim) || (gauge(&v) && !abs) || (abs && units::same(d0, &PRESS) && !v.abs) { res = Err(format!("Row {}: {} does not match the rest of the column{}.", i + 1, dim_name(&v.dim), if units::same(d0, &PRESS) { " (gauge and absolute pressures)" } else { "" })); break; } } else { dim = Some(v.dim); abs = v.abs; }
                        vals.push(v.x());
                        ims.push(v.at(0).1);
                    }
                    Err(m) => { res = Err(format!("Row {}: {m}", i + 1)); break; }
                }
            }
            // A column with a complex cell is complex (an impedance per frequency); otherwise real.
            let im = if ims.iter().any(|y| *y != 0.0) { ims } else { vec![] };
            res.map(|_| Val { v: vals, im, dim: dim.or(unit.as_ref().map(|u| u.dim)).unwrap_or(units::NONE), abs, vec: true, ..Default::default() })
        };
        if all_formulas && j == 0 { if let Ok(v) = &val { if v.vec && !v.mat() { n = v.v.len().min(2000); t.rows = n; co.cells = vec![String::new(); n]; } } }
        // A table shows at most 2,000 rows, typed or worked out (a range of 100,000 values would freeze the window).
        let val = val.and_then(|v| if all_formulas && v.v.len() > 2000 { Err(format!("A table shows at most 2,000 rows; this column has {}. Work it out on a line of its own instead.", v.v.len())) } else { Ok(v) });
        match val {
            Ok(v) => {
                if v.v.len() != n && n > 0 { co.error = format!("{} values for {} rows.", v.v.len(), n); }
                let big = (0..v.v.len()).map(|i| { let (x, y) = v.at(i); x.hypot(y) }).filter(|x| x.is_finite()).fold(0.0f64, f64::max);
                let (k, off, label) = units::display(big, &shown_dim(&v), v.abs, &c.unit, f.us);
                co.unit = label;
                co.cells = (0..n).map(|i| v.v.get(i).filter(|x| x.is_finite()).map(|x| if v.cx() { fmt_cx((x - off) / k, v.at(i).1 / k, f).0 } else { fmt_val((x - off) / k, f).0 }).unwrap_or_default()).collect();
                if !v.cx() && !v.logic { co.nums = (0..n).map(|i| v.v.get(i).map(|x| (x - off) / k).unwrap_or(f64::NAN)).collect(); }
                if !name.is_empty() && co.error.is_empty() {
                    let (_, _, value, unit) = show_val(&v, &c.unit, f);
                    o.defs.push(VarOut { name: canon(name), tex: latex::name(name), value, unit, id: r.id });
                    env.exprs.remove(&canon(name)); env.vars.insert(canon(name), v);
                    known.push(name.into());
                }
            }
            Err(m) => co.error = m,
        }
        if !co.error.is_empty() && first_err.is_none() { first_err = Some(format!("{}: {}", if name.is_empty() { format!("Column {}", j + 1) } else { name.to_string() }, co.error)); }
        t.cols.push(co);
    }
    if let Some(m) = first_err { o.error = Some(ErrOut { msg: m, from: 0, to: 0 }); }
    if let Some(s) = d.source.as_ref().filter(|s| !s.file.is_empty()) {
        t.source = format!("From {}{}{}{}.", s.file, if s.sheet.is_empty() { String::new() } else { format!(", sheet {}", s.sheet) }, if s.range.is_empty() { String::new() } else { format!(", cells {}", s.range) }, if s.read.is_empty() { String::new() } else { format!(", read {}", s.read) });
        if s.formulas > 0 { o.warn = format!("{} of the cells read held formulas in the workbook: their values are those last saved there, not worked out again. Open and save the workbook first if its inputs changed.", s.formulas); }
    }
    if !fixed.is_empty() {
        let (list, one) = (fixed.join(", "), fixed.len() == 1);
        let w = format!("The formula row of {list} {} a single value, which fills every row. The formula row works a column out from the others, such as rho*g*Q*H; to type values, leave it empty and type them in the rows below{}.", if one { "holds" } else { "each hold" }, if n == 0 { " (the table has no rows yet)" } else { "" });
        o.warn = if o.warn.is_empty() { w } else { format!("{} {w}", o.warn) };
    }
    o.table = Some(t);
}

/// A material region: each property the material has becomes a name (ρ_steel, σ_y,steel) with its unit, from
/// the values kept in the sheet (or the library, for a sheet written by hand), at the end of the range chosen.
pub(super) fn material(env: &mut Env, r: &Region, f: &Fmt, known: &mut Vec<String>, o: &mut RegionOut) {
    use crate::materials::{self as mats, KEYS};
    let d: mats::MatData = serde_json::from_value(r.data.clone()).unwrap_or_default();
    let Some(m) = d.mat.clone().or_else(|| mats::find(&d.id).cloned()) else {
        o.error = Some(ErrOut { msg: if d.id.is_empty() { "Choose a material from the list.".into() } else { format!("“{}” is not in this version's materials.", d.id) }, from: 0, to: 0 });
        return;
    };
    let mut mo = MatOut { title: m.name.clone(), family: m.family.clone(), des: m.des.clone(), notes: m.notes.clone(), pick: if d.pick.is_empty() { "typical".into() } else { d.pick.clone() }, draft: m.status == "draft", ..Default::default() };
    if !mats::valid_name(&d.name) {
        o.material = Some(mo);
        o.error = Some(ErrOut { msg: "Give the material a short name of letters and digits, such as steel: its properties become ρ_steel, E_steel …".into(), from: 0, to: 0 });
        return;
    }
    // Names another material (or line) above already defined are replaced from here: say so, as a second
    // material given the same short name would otherwise change the first one's values silently.
    let reused = KEYS.iter().filter(|k| m.props.contains_key(k.0)).any(|k| env.vars.contains_key(&canon(&format!("{}_{}", k.1, d.name))));
    if reused { o.warn = format!("Names ending _{} are already defined above; this material's values replace them from here. Give it another name to keep both.", d.name); }
    for (key, base, what, unit) in KEYS {
        let Some((lo, hi, src)) = m.props.get(key) else { continue };
        if !lo.is_finite() || !hi.is_finite() { continue; }
        let u = if unit.is_empty() { None } else { units::parse(unit).ok() };
        let val = |x: f64| match &u { Some(u) => Val { v: vec![x * u.factor + u.offset], dim: u.dim, abs: u.offset != 0.0, ..Default::default() }, None => Val::plain(x) };
        let v = val(mats::pick(*lo, *hi, &d.pick));
        // Shown in the unit the library keeps (US units on a US sheet).
        // % is the same in both systems: elongation reads 21 %, not 0.21.
        let want = if unit.is_empty() || (f.us && unit != "%") { String::new() } else { units::pretty(unit) };
        let (_, _, value, shown) = show_val(&v, &want, f);
        let (_, _, a, _) = show_val(&val(*lo), &shown, f);
        let (_, _, b, _) = show_val(&val(*hi), &shown, f);
        let raw = format!("{base}_{}", d.name);
        let k = canon(&raw);
        mo.rows.push(MatRow { tex: latex::name(&raw), what: what.to_string(), value: value.clone(), unit: if key == "hv" { "HV".into() } else { shown.clone() }, range: if a == b { String::new() } else { format!("{a} – {b}") }, source: d.sources.get(src).cloned().unwrap_or_else(|| mats::source_title(src)) });
        o.defs.push(VarOut { name: k.clone(), tex: latex::name(&raw), value, unit: shown.clone(), id: r.id });
        env.shown.insert(k.clone(), shown);
        env.exprs.remove(&k);
        env.from_mat.insert(k.clone(), vec![m.name.clone()]);
        if m.status == "draft" { env.mat_draft.insert(m.name.clone()); }
        env.vars.insert(k, v);
        known.push(raw);
    }
    mo.basis = mat_basis(&mo);
    let mut srcs: Vec<String> = mo.rows.iter().map(|x| x.source.clone()).collect();
    srcs.sort();
    srcs.dedup();
    mo.sources = srcs;
    o.material = Some(mo);
}
