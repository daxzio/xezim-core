//! Objects and subtypes of a subprogram whose bounds come from a value or a
//! parameter: a constant takes its bounds from its initial value (§5.3.2.2),
//! and the array attributes (§16.2.3) apply to a subtype with such bounds.

use xezim_core::vhdl;

fn lowered(decls: &str, stmts: &str) -> String {
    let src = format!(
        r#"
library ieee;
use ieee.std_logic_1164.all;
use ieee.numeric_std.all;
entity t is end;
architecture a of t is
  procedure p(x : in std_logic_vector; r : out integer) is
    {decls}
  begin
    {stmts}
  end;
begin
  process
    variable s : std_logic_vector(7 downto 0);
    variable n : integer;
  begin
    p(s, n);
    wait;
  end process;
end;
"#
    );
    vhdl::lower_design(&[("work", "t.vhd", src.as_bytes())])
        .unwrap_or_else(|e| panic!("{}", e.join("\n")))
}

/// A packed value is converted to the struct that holds the constant; it was
/// assigned as it is, which the elaborator rejects.
#[test]
fn a_constant_sized_by_a_packed_value_is_converted() {
    let sv = lowered(
        "constant one : std_logic_vector := std_logic_vector(to_unsigned(1, 8));",
        "r := one'length;",
    );
    let init = sv
        .lines()
        .map(str::trim)
        .find(|l| l.starts_with("vh_o") && l.contains("_one = "))
        .unwrap_or_else(|| panic!("no initial value of one in:\n{sv}"));
    assert!(!init.contains("_one = vh_in_s"), "not converted: {init}");
}

#[test]
fn array_attributes_of_a_subtype_sized_by_a_parameter() {
    for a in ["left", "right", "high", "low", "length"] {
        lowered(
            "subtype t is std_logic_vector(x'range);",
            &format!("r := t'{a};"),
        );
    }
}
