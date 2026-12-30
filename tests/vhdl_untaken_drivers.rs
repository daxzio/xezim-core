//! IEEE 1076-2008 §14.7.2: a process has a driver for every signal it
//! assigns, including in a branch dropped because its condition folds.

use xezim_core::vhdl;

fn lower(decls: &str, body: &str) -> Result<String, String> {
    let src = format!(
        "library ieee; use ieee.std_logic_1164.all; entity t is end; \
         architecture a of t is {decls} begin {body} end;"
    );
    vhdl::lower_design(&[("work", "untaken.vhd", src.as_bytes())]).map_err(|e| e.join("\n"))
}

fn several_drivers(decls: &str, body: &str) {
    let e = lower(decls, body).expect_err("two drivers of an unresolved signal");
    assert!(e.contains("several drivers"), "{e}");
}

const U: &str = "signal u : std_ulogic; signal n : integer;";
const LIVE: &str = "process begin u <= '1'; wait; end process;";

#[test]
fn every_dropped_branch_keeps_its_drivers() {
    for untaken in [
        "if false then u <= '0'; end if;",
        "if true then null; else u <= '0'; end if;",
        "if true then null; elsif n = 1 then u <= '0'; end if;",
        "if n = 1 then null; elsif true then null; else u <= '0'; end if;",
        "if false then case n is when 1 => u <= '0'; when others => null; end case; end if;",
        "if false then for i in 0 to 3 loop u <= '0'; end loop; end if;",
    ] {
        several_drivers(U, &format!("{LIVE} process begin {untaken} wait; end process;"));
    }
}

#[test]
fn generate_iterations_each_drive_the_signal() {
    several_drivers(
        U,
        "g : for k in 0 to 1 generate process begin if k = 1 then u <= '1'; end if; wait; \
         end process; end generate;",
    );
}

/// A called procedure's assignments, and one that calls itself.
#[test]
fn untaken_calls_drive_their_actuals() {
    several_drivers(
        &format!(
            "{U} procedure p(signal s : out std_ulogic; k : integer) is begin \
             if k > 0 then p(s, k - 1); else s <= '0'; end if; end procedure;"
        ),
        &format!("{LIVE} process begin if false then p(u, 3); end if; wait; end process;"),
    );
}

/// Only the named part is driven; one outside the array, or null, is none.
#[test]
fn untaken_parts_drive_only_themselves() {
    let v = "signal v : std_ulogic_vector(0 to 3); signal n : integer;";
    // A null slice.
    lower(
        v,
        "process begin if false then v(1 to 0) <= \"\"; end if; wait; end process; \
         process begin v <= \"1111\"; wait; end process;",
    )
    .expect("a null slice has no driver");
    // Outside the array in the only iteration.
    lower(
        v,
        "g : for k in 0 to 0 generate process begin if k > 0 then v(k - 1) <= '0'; end if; wait; \
         end process; end generate; process begin v <= \"1111\"; wait; end process;",
    )
    .expect("v(-1) has no driver");
    // Disjoint parts.
    lower(
        v,
        "process begin if false then v(0 to 1) <= \"00\"; end if; wait; end process; \
         process begin v(2 to 3) <= \"11\"; wait; end process;",
    )
    .expect("disjoint parts");
    // Overlapping, and an index known only at run time.
    for part in ["v(1 to 2) <= \"00\";", "v(n) <= '0';"] {
        several_drivers(
            v,
            &format!(
                "process begin if false then {part} end if; wait; end process; \
                 process begin v(2 to 3) <= \"11\"; wait; end process;"
            ),
        );
    }
}
