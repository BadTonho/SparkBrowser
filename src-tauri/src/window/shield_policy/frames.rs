//! WebView2 evaluates a live policy change in the main document only. Track the
//! child frames on the UI thread so they receive the same shield change.
use std::{
    cell::RefCell,
    collections::HashMap,
    rc::{Rc, Weak},
};
use webview2_com::{
    FrameChildFrameCreatedEventHandler, FrameCreatedEventHandler,
    FrameDOMContentLoadedEventHandler, FrameDestroyedEventHandler,
    Microsoft::Web::WebView2::Win32::*,
};
use windows_core::{Interface, HSTRING};

#[derive(Default)]
struct Frames {
    live: RefCell<HashMap<usize, ICoreWebView2Frame2>>,
    latest: RefCell<Option<HSTRING>>,
}

// The WebView's FrameCreated handler owns the registry. Neither a child frame
// nor the lookup table should keep it alive after the WebView is closed.
thread_local! {
    static VIEWS: RefCell<HashMap<String, Weak<Frames>>> = RefCell::default();
}

pub(super) fn install(core: &ICoreWebView2, key: String) -> windows_core::Result<()> {
    let frames = Rc::new(Frames::default());
    let owner = frames.clone();
    let handler =
        FrameCreatedEventHandler::create(crate::isolate::com::event(Box::new(move |_, args| {
            if let Some(args) = args {
                crate::error_log::ignored(attach(&owner, unsafe { args.Frame()? }));
            }
            Ok(())
        })));
    unsafe {
        core.cast::<ICoreWebView2_4>()?
            .add_FrameCreated(&handler, &mut 0)?
    };
    VIEWS.with_borrow_mut(|views| {
        views.retain(|_, entry| entry.strong_count() > 0);
        views.insert(key, Rc::downgrade(&frames));
    });
    Ok(())
}

fn attach(frames: &Rc<Frames>, frame: ICoreWebView2Frame) -> windows_core::Result<()> {
    let id = frame.as_raw() as usize;
    let view = frame.cast::<ICoreWebView2Frame2>()?;
    let owner = Rc::downgrade(frames);
    let destroyed =
        FrameDestroyedEventHandler::create(crate::isolate::com::event(Box::new(move |_, _| {
            if let Some(owner) = owner.upgrade() {
                owner.live.borrow_mut().remove(&id);
            }
            Ok(())
        })));
    unsafe { frame.add_Destroyed(&destroyed, &mut 0)? };
    frames.live.borrow_mut().insert(id, view.clone());

    // A navigation already in progress can start with the previous registration.
    let owner = Rc::downgrade(frames);
    let loaded = FrameDOMContentLoadedEventHandler::create(crate::isolate::com::event(Box::new(
        move |_, _| {
            if let Some(owner) = owner.upgrade() {
                let script = owner.latest.borrow().clone();
                let view = owner.live.borrow().get(&id).cloned();
                if let (Some(view), Some(script)) = (view, script) {
                    apply(&view, &script);
                }
            }
            Ok(())
        },
    )));
    unsafe { view.add_DOMContentLoaded(&loaded, &mut 0)? };
    if let Ok(nested) = frame.cast::<ICoreWebView2Frame7>() {
        let owner = Rc::downgrade(frames);
        let child = FrameChildFrameCreatedEventHandler::create(crate::isolate::com::event(
            Box::new(move |_, args| {
                if let (Some(owner), Some(args)) = (owner.upgrade(), args) {
                    crate::error_log::ignored(attach(&owner, unsafe { args.Frame()? }));
                }
                Ok(())
            }),
        ));
        unsafe { nested.add_FrameCreated(&child, &mut 0)? };
    }
    Ok(())
}

fn apply(frame: &ICoreWebView2Frame2, script: &HSTRING) {
    crate::error_log::ignored(unsafe { frame.ExecuteScript(script, None) });
}

pub(super) fn update(key: &str, policy: &str) {
    let Some(owner) = VIEWS.with_borrow(|views| views.get(key).and_then(Weak::upgrade)) else {
        return;
    };
    let script = HSTRING::from(policy);
    owner.latest.replace(Some(script.clone()));
    let live: Vec<_> = owner.live.borrow().values().cloned().collect();
    for frame in live {
        apply(&frame, &script);
    }
}
