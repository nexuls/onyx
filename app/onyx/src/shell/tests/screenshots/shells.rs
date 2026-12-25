//! Pictures of terminals in tabs.

use onyx_terminal::Program;

use super::*;

/// Shows every colour and style, wide characters, and lines made of characters.
const SCRIPT: &str = r#"
printf '\033[1;32mme@home\033[0m \033[1;34m~/Projects\033[0m $ ls --color\n'
printf '\033[34mdocs\033[0m  \033[32mbuild.sh\033[0m  \033[35mphoto.png\033[0m  notes.md\n\n'
for base in 30 90; do for n in 0 1 2 3 4 5 6 7; do
  printf "\033[$((base + n))m color $n \033[0m"; done; echo; done
for n in 0 1 2 3 4 5 6 7; do printf "\033[30;$((40 + n))m color $n \033[0m"; done; echo
printf '\n\033[1mbold\033[0m \033[3mitalic\033[0m \033[4munderlined\033[0m '
printf '\033[9mstruck\033[0m \033[2mdim\033[0m \033[7minverse\033[0m\n\n'
printf '┌────────┬──────┐\n│ 漢字   │ é →  │\n├────────┼──────┤\n│ ██▓▒░  │ ok ✓ │\n└────────┴──────┘\n\n'
printf 'error\033[31m[E0425]\033[0m: cannot find \033[1mvalue\033[0m\n$ '
exec cat
"#;

/// The shell writes from another process.
fn has_written(shell: &Shell, cx: &App) -> bool {
    let tab = shell.files.read(cx).current(cx).read(cx);
    tab.shell()
        .is_some_and(|view| view.read(cx).line(0).contains("ls"))
}

fn save(name: &str, look: Appearance, tree: &Tree, typed: &[&'static str]) {
    let prepare = |shell: &mut Shell, window: &mut Window, cx: &mut Context<Shell>| {
        let program = Program::Other("/bin/sh".into(), vec!["-c".into(), SCRIPT.into()]);
        shell.files.update(cx, |files, cx| {
            files.use_shell(program);
            files.open_shell(tree.path(), window, cx);
        });
    };
    let act = |window: &mut Window, cx: &mut App| {
        bind_keys(cx);
        for key in typed {
            window.dispatch_keystroke(Keystroke::parse(key).unwrap(), cx);
            window.draw(cx).clear(cx);
        }
    };
    let usual = size(px(1000.0), px(680.0));
    save_when(name, usual, look, &tree.path(), prepare, has_written, act);
}

#[test]
#[ignore = "needs a GPU, and writes pictures"]
fn save_screenshots_of_shells() {
    let tree = Tree::new(FILES);
    save("shell-light", Appearance::Light, &tree, &[]);
    save("shell-dark", Appearance::Dark, &tree, &[]);
    save("shell-all", Appearance::Dark, &tree, &["ctrl-shift-a"]);
}
