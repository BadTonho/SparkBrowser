# Publishing on Flathub (planned)

[Português](../../pt-BR/roadmap/flathub.md)

Noted on 2026-12-05. Nothing is implemented. Rules read on that date from the Flathub [requirements](https://docs.flathub.org/docs/for-app-authors/requirements) and [submission](https://docs.flathub.org/docs/for-app-authors/submission) pages; read them again before starting.

## Constraints

- **AI material:** AI-generated code, documentation or packaging must be disclosed, with the affected parts and extent, and reviewers may reject for it. The Flatpak manifest must **not** contain AI-generated or AI-assisted content, and AI tools must not open the pull request or write its commits, description or replies. A person writes all of those.
- **Application ID:** `org.spark.browser` requires control of the matching domain. Without it, use the GitHub form, such as `io.github.badtonho.SparkBrowser`, identical in the manifest and MetaInfo.
- **Build from source:** no network during the build; every Cargo and npm dependency is declared as a source. The published `.rpm` cannot be repackaged.
- **Permissions:** the minimum, using portals where they exist, each one explained in the pull request.

## To do

- [ ] Choose the application ID and check that the name "Spark" raises no trademark or naming problem.
- [ ] Check that the web engine's page isolation works inside the Flatpak sandbox.
- [ ] Turn off Spark's own updater in the Flatpak build.
- [ ] Write the manifest by hand and generate the dependency lists.
- [ ] Adapt the MetaInfo, desktop file, icon and license installation.
- [ ] Build, run and lint locally.
- [ ] Prepare the AI disclosure and submit.
