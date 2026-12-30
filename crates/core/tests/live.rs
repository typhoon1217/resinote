//! Asks the real servers, with a login that is not one: cargo test -p resinote-core -- --ignored

use resinote_core::api::{Api, HoYoLab, Role};
use resinote_core::{codes, cookie::Cookies};

fn stranger() -> HoYoLab {
    let c = "ltoken_v2=v2_x; ltuid_v2=1; ltmid_v2=x; cookie_token_v2=v2_x; account_id_v2=1; account_mid_v2=x";
    HoYoLab::new(Cookies::parse(c).unwrap(), resinote_core::lang::Lang::Ko)
}

#[test]
#[ignore = "network"]
fn a_wrong_login_is_told_from_other_errors() {
    let role = Role { uid: "800000000".into(), region: "os_asia".into(), nickname: String::new(), level: 0 };
    let api = stranger();
    for (what, e) in [
        ("roles", api.roles().unwrap_err()),
        ("notes", api.notes(&role).unwrap_err()),
        ("redeem", api.redeem(&role, "TESTTEST").unwrap_err()),
        ("check-in", api.check_in().unwrap_err()),
    ] {
        println!("{what}: {e}");
        assert!(e.is_login(), "{what}: {e:?}");
    }
}

#[test]
#[ignore = "network"]
fn both_lists_are_there() {
    let offers = codes::fetch().unwrap();
    println!("{} offers", offers.len());
    assert!(offers.iter().any(|o| !o.found.is_empty()));
}
