# Releases assinadas e GitHub Actions automatizado

As releases são publicadas automaticamente pelo **GitHub Actions** ao enviar tags de versão (por exemplo `v1.0.0` ou `v1.1.0-beta.1`), ou geradas localmente. As releases públicas ficam em `BadTonho/SparkBrowser`. Há suporte tanto para pacotes Windows (instalador NSIS e .zip portátil) quanto para uma ampla variedade de distribuições Linux (.AppImage, .deb, .rpm e .tar.gz portátil). Os dois canais mantêm o identificador `org.spark.browser` e compartilham o perfil/banco existente.

## 1. Releases Automatizadas (GitHub Actions)

Primeiro envie as alterações do motor para a branch `main` de `TonhoStudios/lumen`. Após as compilações locais, execute `npm run release:version -- v0.2.4-beta.1` com a tag desejada. O comando roda o Cargo na pasta temporária do sistema para ignorar os ajustes locais do projeto, atualiza o Lumen e confere se todos os pacotes do motor usam o mesmo commit do GitHub. Se o Cargo ou a verificação falhar, o comando restaura o arquivo de dependências anterior. Inclua `src-tauri/Cargo.lock` no commit da versão. Repita essa etapa se uma compilação local reaplicar os ajustes antes de criar a tag.

As páginas do Lumen rodam em `spark-lumen-content`, um segundo executável do mesmo pacote. O Tauri o inclui nos instaladores e pacotes Linux, e o workflow de lançamento o copia para os dois arquivos portáteis. Ele precisa ficar ao lado do `spark-browser`. O `npm run tauri dev` não o compila: execute `npm run lumen:build` uma vez e novamente após atualizar o Lumen. Sem ele, só o Lumen deixa de abrir. Os ajustes locais devem substituir `lumen-webview`, não `lumen-engine`.

Quando você envia uma tag iniciada em `v*`, o workflow `.github/workflows/release.yml` é acionado automaticamente:
1. **Build Windows x64:** Compila o aplicativo, assina o instalador utilizando a chave privada `TAURI_SIGNING_PRIVATE_KEY` salva nos segredos do repositório e gera `SparkBrowser_<version>_x64-setup.exe`, sua assinatura `.sig` e o manifesto `updater.json`. Também empacota `SparkBrowser_<version>_x64-portable.zip` com `spark-browser.exe`, a licença e um marcador `portable.txt`. A cópia portátil não precisa de instalação, compartilha o perfil instalado e não se atualiza sozinha: o instalador a transformaria em uma cópia instalada, então o marcador desliga a atualização automática. Baixe um zip mais novo para atualizá-la. Ela precisa do WebView2 Runtime, que o Windows 10 e 11 já incluem.
2. **Build Linux x64:** Compila o aplicativo com WebKitGTK e gera pacotes para múltiplas distribuições:
   - **`.AppImage` (Universal):** Roda em praticamente todas as distribuições Linux (Fedora, Arch Linux, Manjaro, openSUSE, Pop!_OS, Linux Mint, Debian, Ubuntu, Void, etc.) sem necessitar de root ou instalação.
   - **`.deb` (Debian / Ubuntu):** Pacote nativo para Debian, Ubuntu, Pop!_OS, Linux Mint, Elementary OS e Zorin OS.
   - **`.rpm` (Red Hat / SUSE):** Pacote nativo para Fedora, openSUSE, RHEL, CentOS Stream, AlmaLinux e Rocky Linux. É publicado como `SparkBrowser_<versão>_x86_64.rpm`, o nome que o workflow do Copr baixa (veja [Fedora: Copr](#fedora-copr)).
   - **`portable.tar.gz` (Arquivo Portátil):** Tarball contendo o binário compilado portátil, ideal para empacotadores do Arch Linux (AUR) e ambientes customizados.
3. **Publicação (Modo Rascunho / Draft):** Cria a Release no GitHub como **Draft (Rascunho)**, anexa todos os instaladores compilados, assinaturas e manifestos, e marca automaticamente tags `-beta.*` como **Pre-release**. O modo rascunho permite revisar as notas da versão geradas e inspecionar todos os arquivos anexados privadamente antes de liberar a release para o público.

### Centrais de programas no Linux

`src-tauri/resources/linux/org.spark.browser.metainfo.xml` (AppStream) é o que o GNOME Software e o KDE Discover mostram sobre o Spark: nome, resumo, descrição, categoria e links, em inglês e português. Os três pacotes Linux o instalam em `/usr/share/metainfo`. O `npm run release:version` passa a entrada `<release>` dele para a versão nova, `tests/linux-metainfo.test.mjs` o mantém ligado ao app e os workflows de CI e de release o conferem com `appstreamcli validate` em um job no Ubuntu 24.04, porque o validador do Ubuntu 22.04, onde os pacotes são compilados, é antigo demais para ele.

### Comandos de Instalação no Linux

- **AppImage Universal** (se atualiza sozinho; deixe-o numa pasta em que você possa escrever):
  ```bash
  chmod +x SparkBrowser_*_amd64.AppImage
  ./SparkBrowser_*_amd64.AppImage
  ```
- **Fedora (repositório Copr, atualizado pelo `dnf upgrade`):**
  ```bash
  sudo dnf copr enable tonho/SparkBrowser
  sudo dnf install spark-browser
  ```
- **Debian / Ubuntu / Pop!_OS / Mint (`.deb`):**
  ```bash
  sudo apt install ./Spark_*_amd64.deb
  ```
- **RHEL e outras distribuições rpm (`.rpm`):**
  ```bash
  sudo dnf install ./SparkBrowser_*_x86_64.rpm
  ```
- **openSUSE (`.rpm`):**
  ```bash
  sudo zypper install ./SparkBrowser_*_x86_64.rpm
  ```

### Fedora: Copr

Quem usa Fedora recebe o Spark do projeto Copr [`tonho/SparkBrowser`](https://copr.fedorainfracloud.org/coprs/tonho/SparkBrowser/), então o `dnf upgrade` e o GNOME Software trazem cada versão nova. O Copr compila para as versões do Fedora ativadas no projeto (só x86_64) e assina os pacotes com a chave dele.

- **Quando:** `.github/workflows/copr.yml` roda quando uma release é **publicada** (rascunhos não contam) e ignora pre-releases, então betas nunca chegam ao Copr.
- **O quê:** ele não compila o Spark. Baixa o `SparkBrowser_<versão>_x86_64.rpm` da release, o embrulha com `tools/release/copr/spark-browser.spec` num pacote fonte e o envia com o `copr-cli`. Assim o pacote `spark-browser` tem exatamente os arquivos publicados, e ele substitui o pacote `spark` do `.rpm` do GitHub, então quem instalou esse à mão passa para o repositório no próximo `dnf upgrade`.
- **Resultado:** o job espera as compilações do Copr e falha se alguma falhar. Confira em **Actions → Fedora (Copr)** depois de publicar uma release.
- **Rodar de novo:** **Actions → Fedora (Copr) → Run workflow** com a tag (por exemplo `v0.2.0`). Releases anteriores à 0.2.0 são encontradas pelo nome antigo do rpm, `Spark-<versão>-1.x86_64.rpm`.
- **Token:** o secret `COPR_CONFIG` do repositório guarda o bloco `[copr-cli]` inteiro de <https://copr.fedorainfracloud.org/api/>. Ele expira a cada 180 dias, mais ou menos; quando o job disser que o token é inválido ou expirou, gere um bloco novo nessa página e substitua o secret. Nunca o cole em outro lugar.

### Debian e Ubuntu: repositório APT

A própria release é um repositório APT plano que o `.deb` adiciona na máquina do usuário (veja [atualizações](../features/updates.md#linux-debian-e-ubuntu-pelo-apt)). No job de publicação, `tools/release/apt-repo.sh` cria `Packages`, `Packages.gz`, `Release`, `InRelease` e `Release.gpg` e os assina. **Toda release estável precisa manter esses arquivos**, senão o `apt update` falha para quem tem o repositório.

A chave de assinatura é criada uma vez, fora do repositório, sem senha:

```bash
export GNUPGHOME="$(mktemp -d)"
gpg --batch --passphrase '' --quick-gen-key "Spark Browser APT repository" rsa4096 sign never
gpg --armor --export-secret-keys "Spark Browser APT repository" | gh secret set APT_GPG_PRIVATE_KEY -R BadTonho/SparkBrowser
gpg --armor --export "Spark Browser APT repository" > src-tauri/resources/linux/spark-archive-keyring.asc
```

Guarde uma cópia da chave privada em local seguro e nunca a envie ao Git. Só a chave pública vai para o repositório. As cópias instaladas confiam apenas nela, então perder ou trocar a chave privada interrompe as atualizações até a pessoa instalar um `.deb` novo à mão. O job falha se o secret faltar ou não corresponder à chave pública.

### Antes de criar a tag

O workflow de release compila e publica; ele não executa a suíte de regressões nativas (essa suíte é um workflow separado e manual, o `native.yml`, e ainda não passou nos runners do GitHub). Valide primeiro na sua máquina:

Tags de release não são verificadas por um hook local: valide na sua própria máquina antes (os passos acima). Os dois jobs de release do GitHub executam verificações de arquitetura/segurança antes de empacotar, mas não conseguem comprovar a execução nativa local, então sempre revise as evidências nativas antes de publicar o rascunho.

1. Execute `npm run validate` e os cenários nativos críticos com `npm run test:native:critical` (veja [testes nativos](native-tests.md)).
2. Confirme que o repositório está limpo e segue a [política de zero vazamentos](rules-and-standards.md#regra-1-zero-arquivos-sensíveis-no-github).
3. A partir da versão 0.1.1, garanta que `changelog/<versão>/` existe com `en.md` e `pt-BR.md` (veja o [guia de changelog](changelog.md)). A versão 0.1.0 não tem changelog.

### Passo a passo para lançar uma atualização:

```bash
# 1. Atualizar a versão dos arquivos (package.json, Cargo.toml e tauri.conf.json)
npm run release:version -- v0.2.0

# 2. Revisar e commitar as alterações
git add .
git commit -m "chore: release v0.2.0"

# 3. Criar a tag e enviar ao GitHub
git tag v0.2.0
git push origin main --tags
```

O GitHub Actions compila e assina os pacotes e cria a release como **rascunho**. Nada fica público até você publicar:

1. Abra o rascunho em **Releases** e confira se ele tem o instalador do Windows (`.exe`, `.sig`, `updater.json`) e todos os pacotes Linux (`.AppImage`, `.deb`, `SparkBrowser_<versão>_x86_64.rpm`, `.tar.gz`). O AppImage é publicado como `SparkBrowser_<versão>_amd64.AppImage` com o seu `.sig`, e o `updater.json` o lista como `linux-x86_64-appimage` ao lado de `windows-x86_64`: o job de publicação o acrescenta com `tools/release/add-appimage.mjs` e falha se faltar o AppImage ou a assinatura dele.
2. Revise as notas da versão geradas e edite se precisar.
3. Baixe e teste pelo menos o instalador do Windows e um pacote Linux.
4. Clique em **Publish release**. Tags beta (`-beta.N`) já saem marcadas como **Pre-release**.
5. Numa release estável, confira se **Actions → Fedora (Copr)** terminou (veja [Fedora: Copr](#fedora-copr)).

## 2. Identidade de assinatura

As assinaturas do atualizador utilizam chaves Minisign Ed25519 pelo plugin oficial do Tauri.
- A **Chave Pública** fica incorporada em `src-tauri/tauri.conf.json` no campo `plugins.updater.pubkey`.
- A **Chave Privada** deve ser guardada estritamente nos Secrets do GitHub como `TAURI_SIGNING_PRIVATE_KEY` (e `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` somente se a chave tiver senha; chaves criadas com `npm run release:setup-signing` não têm). Nunca inclua a chave privada em commits no git!

## 3. Builds manuais locais (Alternativa)

1. Execute `npm run release:version -- v1.1.0-beta.1` ou `npm run release:version -- v1.1.0`. Isso sincroniza metadados npm, configuração Tauri, versão do pacote Cargo e lockfile; não cria uma tag.
2. Execute a [validação](validation.md), revise status/diffs/regras de ignore procurando conteúdo sensível e faça o commit. Crie a tag local correspondente nesse commit, por exemplo `git tag v1.1.0-beta.1`.
3. Execute `npm run release:build -- v1.1.0-beta.1`. Notas opcionais: `npm run release:build -- v1.1.0-beta.1 --notes caminho/notas.md`. O comando exige checkout limpo, versões correspondentes e tag apontando para HEAD. Ele executa `validate --native` e verifica novamente o checkout antes de acessar material de assinatura ou gerar o pacote; falhas interrompem a release. Configure os drivers nativos e mantenha as dependências Rust em cache antes. Ferramentas NSIS do Tauri ausentes são baixadas no primeiro build.
   A chave privada de assinatura é lida de `~/.spark-signing/updater.key`, ou da antiga `~/.veloce-signing/updater.key` quando é lá que ela ainda está; `SPARK_SIGNING_KEY_PATH` substitui as duas (veja [Atualizando a partir do nome Veloce](../features/rename-migration.md)).
4. A saída fica em `.cache/release-artifacts/<tag>/`. Envie somente `SparkBrowser_<version>_x64-setup.exe`, seu `.sig` e `updater.json` à release dessa tag exata. Uma release montada só assim não traz o AppImage, então o AppImage do Linux não se atualiza para ela. Não envie `build-config.json`, caches, perfis ou arquivos privados de assinatura. O manifesto também incorpora a assinatura.
5. Envie o commit/tag revisados e publique a release no GitHub manualmente. Marque `*-beta.N` como **Pre-release**; estáveis não devem ter essa marcação. Envie os três arquivos antes de publicar. Uma tag isolada não é uma atualização.

Os artefatos têm nomes fixos sem espaços; os manifestos apontam para aquela tag, sem usar `/latest`. Manifestos/instaladores ausentes geram erro de distribuição; manifestos que indicam outra arquitetura são ignorados. A consulta percorre até 2.000 releases e informa erro se ultrapassar esse limite. Os horários de nova tentativa do limite da API GitHub são respeitados. A primeira versão com atualizador exige instalação manual; uma release assinada, completa e superior é necessária para as seguintes. As ferramentas nunca enviam nem publicam arquivos.

## Validação isolada

`cargo test --manifest-path src-tauri/Cargo.toml` inclui um teste de integração que assina bytes artificiais com chaves temporárias e exercita o plugin oficial com assinaturas válidas, adulteração, reaproveitamento com outra versão e downloads interrompidos. Nenhum instalador é executado.

```powershell
npm run test:updater:build
cargo test --manifest-path src-tauri/Cargo.toml --test updater_signatures isolated_nsis_fixtures -- --ignored
npm run test:native:build
```

A ferramenta gera pacotes NSIS beta/estável em `.cache/update-fixtures/`, identificador `org.spark.browser.updater-tests`, com chave temporária apagada ao final. A verificação Rust adicional valida os dois instaladores reais pelo plugin oficial. Isso reutiliza o cache nativo isolado: recompile o executável nativo normal antes da suíte. Nenhum instalador é executado e nenhuma chave de produção é usada. Aplicativos de teste isolados desabilitam consultas reais de atualização ao GitHub.

A execução dos instaladores, atualização/reinício e restauração do perfil instalado ainda exigem uma VM Windows descartável, indisponível na máquina da implementação. Gerar pacotes e verificar assinaturas não equivale a aprovar a execução dos instaladores. Na VM, instale a beta de teste, crie workspaces/notas/abas artificiais, feche, instale a estável superior e confira versão/dados. Não leve perfis nem chaves de produção à VM. A distribuição real pelo GitHub também exige releases assinadas publicadas; a implementação não as publica.
