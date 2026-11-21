use crate::pack::{Binding, BindingKind, Source};

/// "'_Zoom _Extents" -> "Zoom Extents"
pub fn display_name(macro_text: &str) -> String {
    macro_text
        .split_whitespace()
        .map(|w| w.trim_start_matches(['\'', '!', '_', '-']))
        .filter(|w| !w.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

/// Parse aliases from Rhino's settings-Scheme__Default.xml (<child key="AliasList"> ... <value key="X">macro</value>).
pub fn parse(text: &str) -> Result<Vec<Binding>, roxmltree::Error> {
    let text = text.trim_start_matches('\u{feff}');
    let doc = roxmltree::Document::parse(text)?;
    let mut out = Vec::new();
    for list in doc
        .descendants()
        .filter(|n| n.has_tag_name("child") && n.attribute("key") == Some("AliasList"))
    {
        for v in list.descendants().filter(|n| n.has_tag_name("value")) {
            if let (Some(key), Some(cmd)) = (v.attribute("key"), v.text()) {
                let cmd = cmd.trim().to_string();
                out.push(Binding {
                    kind: BindingKind::Alias,
                    trigger: key.to_string(),
                    description: Some(display_name(&cmd)),
                    command: cmd,
                    category: None,
                    source: Source::User,
                });
            }
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    // Mirrors the real structure in Ethan's settings-Scheme__Default.xml, including the BOM.
    const FIXTURE: &str = "\u{feff}<?xml version=\"1.0\" encoding=\"utf-8\"?>\r\n\
<settings id=\"2.0\">\r\n\
  <settings>\r\n\
    <child key=\"OpenGL\"><entry key=\"AntialiasMode\">3</entry></child>\r\n\
    <child key=\"AliasList\">\r\n\
      <entry key=\"AliasDictionary\">\r\n\
        <dictionary>\r\n\
          <value key=\"Z\">'_Zoom</value>\r\n\
          <value key=\"ZE\">'_Zoom _Extents</value>\r\n\
          <value key=\"G\">! _-Grid _ShowGrid _Toggle _Enter</value>\r\n\
        </dictionary>\r\n\
      </entry>\r\n\
    </child>\r\n\
  </settings>\r\n\
</settings>\r\n";

    #[test]
    fn parses_alias_dictionary_with_bom() {
        let v = parse(FIXTURE).unwrap();
        assert_eq!(v.len(), 3);
        assert_eq!(v[0].trigger, "Z");
        assert_eq!(v[0].command, "'_Zoom");
        assert_eq!(v[1].description.as_deref(), Some("Zoom Extents"));
    }

    #[test]
    fn display_name_strips_rhino_macro_prefixes() {
        assert_eq!(display_name("'_Zoom _Extents"), "Zoom Extents");
        assert_eq!(display_name("! _-Grid _ShowGrid"), "Grid ShowGrid");
    }

    #[test]
    fn invalid_xml_is_an_error_not_a_panic() {
        assert!(parse("<settings><child").is_err());
    }
}
