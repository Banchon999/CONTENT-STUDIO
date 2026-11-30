use ipc::Address;

#[test]
fn well_known_names_differ_for_different_thai_usernames() {
    let a = Address::well_known_for("acs-gateway", "สมชาย");
    let b = Address::well_known_for("acs-gateway", "สมหญิง");
    assert_ne!(a, b);
    assert_eq!(a, Address::well_known_for("acs-gateway", "สมชาย"));
}
