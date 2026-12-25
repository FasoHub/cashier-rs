use fasohub_cashier::info;

#[test]
fn exposes_public_package_info() {
    let meta = info();
    assert_eq!(meta.name, "fasohub-cashier");
    assert_eq!(meta.target, "laravel-rust");
}
