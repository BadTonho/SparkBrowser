//! Prototype of filter list scriptlet injection, active only in the isolated native-test
//! application. It checks the path a real feature would take: the engine turns `+js(...)` rules into
//! a script, which is registered when a tab is created and runs only on the rules' own sites. The
//! rules and the scriptlet are written here; no downloaded code is involved. See
//! `docs/en/roadmap/scriptlet-feasibility.md`.
use adblock::{
    lists::{FilterSet, ParseOptions},
    resources::{MimeType, Resource, ResourceType},
    Engine,
};
use base64::{engine::general_purpose::STANDARD, Engine as _};

const NATIVE_TESTS_IDENTIFIER: &str = "org.spark.browser.native-tests";
/// The loopback fixture and the site the prototype is meant for.
const HOSTS: [&str; 2] = ["127.0.0.1", "youtube.com"];
const RULES: &str = "\
127.0.0.1##+js(spark-prototype-probe, __sparkPrototypeConstant, from-scriptlet)
youtube.com##+js(spark-prototype-probe, __sparkPrototypeConstant, from-scriptlet)
";

/// A JavaScript expression for the host name of the document a script runs in. WebView2 was seen
/// running the scripts of a same-origin frame only on its first, blank document, whose window the
/// real document then keeps. That blank document has no host name, only the origin it inherited
/// from the page that made it.
const FRAME_HOST: &str =
    "location.hostname||(()=>{try{return new URL(self.origin).hostname}catch(e){return''}})()";

fn engine() -> Engine {
    let mut set = FilterSet::new(false);
    set.add_filter_list(RULES.to_owned(), ParseOptions::default());
    let mut engine = Engine::new_with_filter_set(set);
    engine.use_resources([Resource {
        name: "spark-prototype-probe.js".into(),
        aliases: Vec::new(),
        kind: ResourceType::Mime(MimeType::ApplicationJavascript),
        content: STANDARD.encode(include_str!("scriptlet_prototype.js")),
        dependencies: Vec::new(),
        permission: Default::default(),
    }]);
    engine
}

/// The scripts of every prototype host, each one doing nothing outside its host and subdomains.
/// What the engine generates stays inside a function, so it leaves no names on the page.
fn script() -> Option<String> {
    let engine = engine();
    let parts: Vec<String> = HOSTS
        .iter()
        .filter_map(|host| {
            let injected = engine
                .url_cosmetic_resources(&format!("https://{host}/"))
                .injected_script;
            if injected.is_empty() {
                return None;
            }
            let host = serde_json::to_string(host).expect("host serializable");
            Some(format!(
                "(()=>{{const d={host},h={FRAME_HOST};if(h!==d&&!h.endsWith('.'+d))return;\n{injected}}})();"
            ))
        })
        .collect();
    (!parts.is_empty()).then(|| parts.join("\n"))
}

/// The script to register in a new tab of the application `identifier`, if any.
pub fn initializer(identifier: &str) -> Option<String> {
    (identifier == NATIVE_TESTS_IDENTIFIER)
        .then(script)
        .flatten()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_isolated_test_application_gets_the_script() {
        assert!(initializer("org.spark.browser").is_none());
        assert!(initializer(NATIVE_TESTS_IDENTIFIER).is_some());
    }

    #[test]
    fn the_engine_builds_one_guarded_call_for_each_host() {
        let script = script().unwrap();
        for host in HOSTS {
            assert!(script.contains(&format!("const d=\"{host}\",h={FRAME_HOST};")));
        }
        assert_eq!(
            script
                .matches("sparkPrototypeProbe(\"__sparkPrototypeConstant\", \"from-scriptlet\")")
                .count(),
            HOSTS.len()
        );
        assert_eq!(
            script.matches("function sparkPrototypeProbe(").count(),
            HOSTS.len()
        );
    }
}
