//! The default binding of a component (§7.3.3) reaches the library of the
//! unit that declares the component, not only the working library; and a
//! generic actual may call a function that declares an access variable.

use xezim_core::vhdl;

fn lowered(srcs: &[(&str, &str, &str)]) -> String {
    let srcs: Vec<_> = srcs
        .iter()
        .map(|(l, p, t)| (*l, *p, t.as_bytes()))
        .collect();
    vhdl::lower_design(&srcs).unwrap_or_else(|e| panic!("{}", e.join("\n")))
}

const LIB1: &str = r#"
entity leaf is end;
architecture a of leaf is
begin
  process begin report "leaf of lib1"; wait; end process;
end;
package comps is
  component leaf is end component;
end;
"#;

const TOP: &str = r#"
library lib1;
use lib1.comps.all;
entity t is end;
architecture a of t is
begin
  u : leaf;
end;
"#;

#[test]
fn binds_in_the_library_of_the_component() {
    let sv = lowered(&[("lib1", "leaf.vhd", LIB1), ("work", "t.vhd", TOP)]);
    assert!(sv.contains("leaf of lib1"), "leaf is not bound:\n{sv}");
}

/// An entity of the working library is still found first.
#[test]
fn working_library_comes_first() {
    let local = LIB1.replace("leaf of lib1", "leaf of work");
    let local = &local[..local.find("package").unwrap()];
    let sv = lowered(&[
        ("lib1", "leaf.vhd", LIB1),
        ("work", "local.vhd", local),
        ("work", "t.vhd", TOP),
    ]);
    assert!(sv.contains("leaf of work") && !sv.contains("leaf of lib1"));
}

#[test]
fn static_call_with_an_unused_access_variable() {
    let sv = lowered(&[(
        "work",
        "t.vhd",
        r#"
use std.textio.all;
package p is function f(i : integer) return string; end;
package body p is
  function f(i : integer) return string is
    variable l : line;
  begin
    return "value " & integer'image(i);
  end;
end;
entity msg is generic (m : string := ""); end;
architecture a of msg is
begin
  process begin report m; wait; end process;
end;
use work.p.all;
entity t is end;
architecture a of t is
begin
  u : entity work.msg generic map (f(42));
end;
"#,
    )]);
    assert!(sv.contains("value 42"), "{sv}");
}
