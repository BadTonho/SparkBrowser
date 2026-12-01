# Spark 0.1.9

## Improvements

- Ad blocking filter lists that fail to update are now retried within minutes instead of a day later, and one unavailable list no longer holds back the others.

## Fixes

- Fixed fingerprinting protection not applying inside frames, which let a page read your graphics card, processor and memory details through them.
- On Windows, fixed turning a site's shields, tracker blocking or fingerprinting protection on or off not fully taking effect in a tab that was already open.
- Fixed changing a site's protections discarding what was in other tabs, such as text typed into a form, the next time you switched tabs.
