fn main() {
    let out_dir = std::env::var("OUT_DIR").unwrap();
    // ABI tests compare this generated file with the one embedded in the CLI.
    csbindgen::Builder::default()
        .input_extern_file("src/lib.rs")
        .input_extern_file("src/stage.rs")
        .input_extern_file("src/host.rs")
        .input_extern_file("src/frame.rs")
        .input_extern_file("src/events.rs")
        .input_extern_file("src/event_packet.rs")
        .input_extern_file("src/node_getters.rs")
        .input_extern_file("src/node_setters.rs")
        .input_extern_file("src/controls.rs")
        .input_extern_file("src/text.rs")
        .input_extern_file("src/scroll.rs")
        .input_extern_file("src/animation.rs")
        .input_extern_file("src/list.rs")
        .input_extern_file("src/resources.rs")
        .input_extern_file("src/style_sheet.rs")
        .csharp_dll_name("yio_ffi_c")
        .csharp_namespace("Yio.Bindings")
        .csharp_class_name("Native")
        .csharp_use_function_pointer(false)
        .generate_csharp_file(format!("{}/YioBindings.cs", out_dir))
        .expect("csbindgen csharp gen");
}
