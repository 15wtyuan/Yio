use yio_compiler::build::{pack_components, Component};

#[test]
fn undeclared_keyframe_channels_and_variables_cannot_create_a_package() {
    for decl in [
        "filter: grayscale(1)",
        "border-radius: 4px",
        "opacity: var(--alpha, .5)",
        "--tone:#fff",
    ] {
        let html = format!(
            "<style>\n@keyframes signal {{ from {{opacity:0}} to {{\n  {decl};\n}} }}\n</style><div></div>"
        );
        let err = pack_components(&[Component {
            name: "game".into(),
            html_rel: "ui/game.html".into(),
            src: html,
        }])
        .expect_err("unsupported keyframe produced a package");
        let diagnostic = err
            .diagnostics
            .iter()
            .find(|d| d.message.contains("@keyframes signal"))
            .unwrap();
        assert_eq!(
            (diagnostic.file.as_str(), diagnostic.line, diagnostic.column),
            ("ui/game.html", 3, 3)
        );
        assert!(diagnostic.message.contains(decl.split(':').next().unwrap()));
    }
}
