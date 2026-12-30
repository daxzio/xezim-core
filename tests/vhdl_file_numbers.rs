//! The run-time checks take the source file as a number: a function with a
//! string argument that may stop the simulation is not compiled into its
//! caller. `vh_file` gives the name back, in the messages only.

use xezim_core::vhdl;

const PKG: &str = r#"
package p is
  type t is array (natural range <>) of integer range 0 to 9;
  function pick(a : t; i : integer) return integer;
end package;
package body p is
  function pick(a : t; i : integer) return integer is
  begin
    return a(i);
  end function;
end package body;
"#;

const TOP: &str = r#"
use work.p.all;
entity e is end;
architecture a of e is
  signal v : t(0 to 3) := (others => 0);
  signal n : integer := 1;
begin
  process
    variable r : t(0 to 3) := (others => 0);
  begin
    wait for 1 ns;
    r(n) := n;
    v(n) <= pick(v, n) + integer'value("1");
    r(0 to n) := r(n to n + n);
    report "done";
    wait;
  end process;
end architecture;
"#;

fn lowered() -> String {
    vhdl::lower_design(&[
        ("work", "dir/pkg.vhd", PKG.as_bytes()),
        ("work", "dir/top \"x\".vhd", TOP.as_bytes()),
    ])
    .unwrap_or_else(|e| panic!("{}", e.join("\n")))
}

/// The number `vh_file` gives `path` (an SV string).
fn number(sv: &str, path: &str) -> String {
    let names = &sv[sv.find("function automatic string vh_file(int f)").expect("vh_file")..];
    let end = names.find("endfunction").unwrap();
    names[..end]
        .lines()
        .find_map(|l| l.trim().strip_suffix(&format!(": return {path};")))
        .unwrap_or_else(|| panic!("{path} is not in:\n{}", &names[..end]))
        .to_string()
}

#[test]
fn checks_take_the_number_of_their_file() {
    let sv = lowered();
    let top = number(&sv, r#""dir/top \"x\".vhd""#);
    let pkg = number(&sv, r#""dir/pkg.vhd""#);
    assert_ne!(top, pkg);
    // `r(n)` on line 12 of the second file, `a(i)` on line 9 of the first.
    let ends = |n: &str, line: u32| format!(", {n}, {line})");
    for end in [ends(&top, 12), ends(&pkg, 9)] {
        assert!(
            sv.lines().any(|l| l.contains("vh_ix(") && l.contains(&end)),
            "no index check ends in `{end}`:\n{sv}"
        );
    }
}

#[test]
fn only_reports_and_messages_have_the_name() {
    let sv = lowered();
    for l in sv.lines().filter(|l| l.contains(".vhd\"")) {
        let l = l.trim();
        assert!(
            l.contains(": return \"") || l.contains("vh_report(") || l.contains("vh_fatal("),
            "a file name outside a message: {l}"
        );
    }
    for l in sv.lines().filter(|l| l.contains("string file")) {
        assert!(l.contains("vh_report("), "a check takes the file as a string: {l}");
    }
    // A message that prints the number instead of the name.
    for l in sv.lines().filter(|l| l.contains("at %s:%0d")) {
        assert!(l.contains("vh_file(file), line)") || l.contains(".vhd\""), "{l}");
    }
    assert!(sv.contains(r#"vh_report("dir/top \"x\".vhd", 15"#), "{sv}");
}
