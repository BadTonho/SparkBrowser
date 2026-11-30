//! Document contexts and out-of-process iframe sessions, retained only on the UI thread.
use super::{current, protocol::call, signals};
use crate::isolate::MainThread as _;
use crate::isolate::PlatformAccess as _;
use serde_json::{json, Value};
use std::{cell::RefCell, collections::HashMap};
use tauri::AppHandle;
use webview2_com::{
    CallDevToolsProtocolMethodCompletedHandler, CoTaskMemPWSTR,
    DevToolsProtocolEventReceivedEventHandler, Microsoft::Web::WebView2::Win32::*,
};
use windows_core::{Interface, PCWSTR};

#[derive(Clone)]
struct Context {
    unique: String,
    origin: String,
    session: String,
    document: Option<String>,
    sequence: u64,
}
#[derive(Default)]
struct ViewContexts {
    token: String,
    contexts: HashMap<(String, i64), Context>,
}
thread_local! {static VIEWS:RefCell<HashMap<String,ViewContexts>>=RefCell::new(HashMap::new());}

/// Counts only: no context identifiers or document metadata leave the UI thread.
pub async fn resource_counts(app: &AppHandle) -> Result<(usize, usize), String> {
    let (tx, rx) = tokio::sync::oneshot::channel();
    app.run_on_main_thread_isolated(move || {
        let counts = VIEWS.with(|views| {
            let views = views.borrow();
            (views.len(), views.values().map(|v| v.contexts.len()).sum())
        });
        crate::error_log::ignored(tx.send(counts));
    })
    .map_err(|e| e.to_string())?;
    tokio::time::timeout(std::time::Duration::from_secs(5), rx)
        .await
        .map_err(|e| e.to_string())?
        .map_err(|e| e.to_string())
}
pub fn session(label: &str, token: &str, unique: &str) -> Option<String> {
    VIEWS.with(|m| {
        let m = m.borrow();
        let v = m.get(label)?;
        if v.token != token {
            return None;
        }
        v.contexts
            .values()
            .find(|c| c.unique == unique)
            .map(|c| c.session.clone())
    })
}
pub fn snapshot(label: &str) -> Option<(String, Vec<String>)> {
    VIEWS.with(|m| {
        m.borrow().get(label).map(|v| {
            (
                v.token.clone(),
                v.contexts.values().map(|c| c.unique.clone()).collect(),
            )
        })
    })
}
pub fn clear(app: &AppHandle, label: &str) {
    VIEWS.with(|m| m.borrow_mut().remove(label));
    if let Some(id) = label.strip_prefix("content-webview-") {
        signals::remove(app, id, None);
    }
}
fn remove_session(app: &AppHandle, label: &str, session: &str) {
    let removed = VIEWS.with(|m| {
        let mut m = m.borrow_mut();
        let Some(v) = m.get_mut(label) else {
            return Vec::new();
        };
        let removed: Vec<_> = v
            .contexts
            .values()
            .filter(|c| c.session == session)
            .map(|c| c.unique.clone())
            .collect();
        v.contexts.retain(|_, c| c.session != session);
        removed
    });
    if let Some(id) = label.strip_prefix("content-webview-") {
        for c in removed {
            signals::remove(app, id, Some(&c));
        }
    }
}
/// `content_binding` is the tab's random name for content messages (see
/// `security::bridge::content_binding_name`). Only the top-level session gets it: content messages
/// are accepted from the top frame alone, so out-of-process frames have no reason to see the name.
fn enable(core: &ICoreWebView2, session: &str, content_binding: Option<&str>) {
    let content = content_binding.map(|name| ("Runtime.addBinding", json!({ "name": name })));
    for (method, params) in [
        Some(("Runtime.addBinding", json!({"name":"__sparkMediaSignal"}))),
        content,
        Some(("Runtime.enable", json!({}))),
        Some((
            "Target.setAutoAttach",
            json!({"autoAttach":true,"waitForDebuggerOnStart":false,"flatten":true,"filter":[{"type":"iframe","exclude":false},{"exclude":true}]}),
        )),
    ]
    .into_iter()
    .flatten()
    {
        crate::error_log::ignored(call(
            core,
            session,
            method,
            &params,
            &CallDevToolsProtocolMethodCompletedHandler::create(crate::isolate::com::completed(Box::new(|_, _| Ok(())))),
        ));
    }
}
pub fn install(app: &AppHandle, view: &tauri::Webview, token: &str) -> Result<(), String> {
    let (app, label, token) = (app.clone(), view.label().to_string(), token.to_string());
    view.with_webview_isolated(move |p| unsafe {
        let Ok(core) = p.controller().CoreWebView2() else {
            return;
        };
        VIEWS.with(|m| {
            m.borrow_mut().insert(
                label.clone(),
                ViewContexts {
                    token: token.clone(),
                    ..Default::default()
                },
            )
        });
        for event in [
            "Runtime.executionContextCreated",
            "Runtime.executionContextDestroyed",
            "Runtime.executionContextsCleared",
            "Runtime.bindingCalled",
            "Target.attachedToTarget",
            "Target.detachedFromTarget",
        ] {
            let name: Vec<u16> = event.encode_utf16().chain(Some(0)).collect();
            let Ok(receiver) = core.GetDevToolsProtocolEventReceiver(PCWSTR(name.as_ptr())) else {
                continue;
            };
            let (a, l, t) = (app.clone(), label.clone(), token.clone());
            crate::error_log::ignored(receiver.add_DevToolsProtocolEventReceived(
                &DevToolsProtocolEventReceivedEventHandler::create(crate::isolate::com::event(
                    Box::new(move |sender, args| {
                        if !current(&a, &l, &t) {
                            return Ok(());
                        }
                        let Some(args) = args else {
                            return Ok(());
                        };
                        let mut raw = Default::default();
                        args.ParameterObjectAsJson(&mut raw)?;
                        let Ok(value) =
                            serde_json::from_str::<Value>(&CoTaskMemPWSTR::from(raw).to_string())
                        else {
                            return Ok(());
                        };
                        let session = if let Ok(args) =
                            args.cast::<ICoreWebView2DevToolsProtocolEventReceivedEventArgs2>()
                        {
                            let mut raw = Default::default();
                            args.SessionId(&mut raw)?;
                            CoTaskMemPWSTR::from(raw).to_string()
                        } else {
                            String::new()
                        };
                        match event {
                            "Target.attachedToTarget" => {
                                if value["targetInfo"]["type"] == "iframe" {
                                    if let (Some(core), Some(session)) =
                                        (sender, value["sessionId"].as_str())
                                    {
                                        enable(&core, session, None);
                                    }
                                }
                            }
                            "Target.detachedFromTarget" => {
                                if let Some(session) = value["sessionId"].as_str() {
                                    remove_session(&a, &l, session);
                                }
                            }
                            "Runtime.executionContextsCleared" => remove_session(&a, &l, &session),
                            "Runtime.executionContextCreated" => {
                                let c = &value["context"];
                                if c["auxData"]["isDefault"] == true {
                                    if let (Some(id), Some(unique)) =
                                        (c["id"].as_i64(), c["uniqueId"].as_str())
                                    {
                                        VIEWS.with(|m| {
                                            if let Some(v) = m.borrow_mut().get_mut(&l) {
                                                if v.contexts.len() < 64 {
                                                    v.contexts.insert(
                                                        (session.clone(), id),
                                                        Context {
                                                            unique: unique.into(),
                                                            origin: c["origin"]
                                                                .as_str()
                                                                .unwrap_or_default()
                                                                .into(),
                                                            session,
                                                            document: None,
                                                            sequence: 0,
                                                        },
                                                    );
                                                }
                                            }
                                        });
                                    }
                                }
                            }
                            "Runtime.executionContextDestroyed" => {
                                if let Some(id) = value["executionContextId"].as_i64() {
                                    let removed = VIEWS.with(|m| {
                                        m.borrow_mut()
                                            .get_mut(&l)
                                            .and_then(|v| v.contexts.remove(&(session, id)))
                                    });
                                    if let (Some(c), Some(id)) =
                                        (removed, l.strip_prefix("content-webview-"))
                                    {
                                        signals::remove(&a, id, Some(&c.unique));
                                    }
                                }
                            }
                            "Runtime.bindingCalled" => {
                                let content = value["name"].as_str()
                                    == Some(
                                        crate::security::bridge::content_binding_name(&t).as_str(),
                                    );
                                if !content && value["name"] != "__sparkMediaSignal" {
                                    return Ok(());
                                }
                                let context = VIEWS.with(|m| {
                                    m.borrow().get(&l).and_then(|v| {
                                        value["executionContextId"]
                                            .as_i64()
                                            .and_then(|id| v.contexts.get(&(session, id)).cloned())
                                    })
                                });
                                if content {
                                    if let (Some(context), Some(raw), Some(core)) =
                                        (context, value["payload"].as_str(), sender)
                                    {
                                        if context.session.is_empty() {
                                            let mut source = Default::default();
                                            core.Source(&mut source)?;
                                            let source = CoTaskMemPWSTR::from(source).to_string();
                                            if let Ok(url) = url::Url::parse(&source) {
                                                crate::window::content_bridge::receive(
                                                    &a,
                                                    &l,
                                                    &t,
                                                    raw,
                                                    &context.origin,
                                                    &url.origin().ascii_serialization(),
                                                );
                                            }
                                        }
                                    }
                                    return Ok(());
                                }
                                if let (Some(c), Some(raw), Some(id)) = (
                                    context,
                                    value["payload"].as_str().filter(|s| s.len() <= 2048),
                                    l.strip_prefix("content-webview-"),
                                ) {
                                    if let Some(payload) = super::signal_message::parse(raw, &t) {
                                        let accepted = VIEWS.with(|views| {
                                            let mut views = views.borrow_mut();
                                            let Some(context) = views.get_mut(&l).and_then(|v| {
                                                v.contexts
                                                    .values_mut()
                                                    .find(|entry| entry.unique == c.unique)
                                            }) else {
                                                return false;
                                            };
                                            if payload.sequence <= context.sequence
                                                || context.document.as_deref().is_some_and(
                                                    |document| document != payload.document,
                                                )
                                            {
                                                return false;
                                            }
                                            context.document = Some(payload.document.clone());
                                            context.sequence = payload.sequence;
                                            true
                                        });
                                        if accepted {
                                            signals::receive(&a, id, &c.unique, &payload);
                                        }
                                    }
                                }
                            }
                            _ => {}
                        }
                        Ok(())
                    }),
                )),
                &mut 0,
            ));
        }
        enable(
            &core,
            "",
            Some(&crate::security::bridge::content_binding_name(&token)),
        );
    })
    .map_err(|_| "media.unavailable".into())
}
