fn main() {
    contract::build_rust(std::path::Path::new("../app.contract")).expect("contract rust");
    contract::build_module_rust(std::path::Path::new("../app.contract")).expect("module bindings");
}
