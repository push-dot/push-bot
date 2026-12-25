use exact_runner::{DataError, DataSource, Runner, Value};

struct NoData;

impl DataSource for NoData {
    fn query(&mut self, source: &str, _: &[Value]) -> Result<Value, DataError> {
        Err(DataError::UnknownSource(source.into()))
    }
}

#[test]
fn italic_is_never_lighter_than_its_line_and_bold_italic_is_bold() {
    let italic_weight = include_str!("../features/chat/components/weights.contract");
    let source = format!(
        r#"{italic_weight}
component App
  view
    column
      text "a" font-weight=italicWeight(400, false) testId="paragraph"
      text "a" font-weight=italicWeight(600, false) testId="heading"
      text "a" font-weight=italicWeight(700, false) testId="cell-bold"
      text "a" font-weight=italicWeight(400, true) testId="bold-italic"
"#
    );
    let plan = contract::bake(contract::compile(&source).unwrap(), NoData).unwrap();
    let r = Runner::boot(plan, NoData, exact_kernel::Kernel::with_monospace(), Default::default(), "/").unwrap();
    let k = r.kernel();
    let weight = |id: &str| k.node_by_key(k.find_by_test_id(id)[0]).unwrap().effective_style().font_weight;
    assert_eq!(weight("paragraph"), 500);
    assert_eq!(weight("heading"), 600);
    assert_eq!(weight("cell-bold"), 700);
    assert_eq!(weight("bold-italic"), 700);
}
