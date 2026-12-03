# Integração como Navegador Padrão

[English](../../en/features/default-browser.md)

O Spark pode ser registrado e selecionado como navegador padrão no **Windows** e no **Linux**, permitindo que links `http://` e `https://` clicados em outros aplicativos abram diretamente no Spark.

## Fronteira de Segurança

O Spark restringe intencionalmente a navegação em guias e os argumentos externos de inicialização (`launch_action::web_url`) a URLs `http://` e `https://` sem credenciais embutidas (até `2048` caracteres). URLs locais `file://` e esquemas como `javascript:` ou `spark://` são recusados.

Por isso, o Spark registra **apenas associações de protocolo `http` e `https`** (sem associar arquivos `.html` locais).

## Como Links Externos São Tratados

1. **Leitura de URL posicional (`src-tauri/src/launch_action.rs`):** Quando o sistema operacional chama o Spark passando uma URL (por exemplo, `Spark.exe "https://example.com"` ou `spark https://example.com`), `launch_action::parse` valida o argumento posicional via `web_url` e gera `LaunchAction::OpenUrl(url)`.
2. **Instância já aberta (`src-tauri/src/instance_link.rs`):** Se o perfil de destino já estiver em execução, o novo processo encaminha `OpenUrl(url)` pelo canal local autenticado para o processo ativo, que abre a URL em uma nova aba e traz a janela principal para frente (ou guarda na fila até o desbloqueio quando o Bloqueio do Aplicativo estiver ativo).
3. **Seletor de perfis (`src-tauri/src/commands/profiles.rs`):** Quando a opção de perguntar qual perfil abrir ao iniciar está ativa, o seletor preserva o pedido `OpenUrl` e o encaminha ao perfil escolhido.

## Detalhes por Plataforma

### Windows
- **Registro no instalador (`src-tauri/resources/windows/installer-hooks.nsh`):** O instalador NSIS por usuário grava as chaves `HKCU` em `Software\Classes\SparkURL`, `Software\Clients\StartMenuInternet\Spark` (com `Capabilities\URLAssociations` para `http` e `https`) e `Software\RegisteredApplications`, removendo tudo na desinstalação.
- **Registro em execução e Configurações (`src-tauri/src/default_browser/windows.rs`):** Clicar em **Definir como navegador padrão** em *Configurações → Pesquisa e Navegação* atualiza o registro `HKCU` para o executável atual e abre a tela *Aplicativos padrão* do Windows (`ms-settings:defaultapps?registeredAppUser=Spark`, com fallback para `ms-settings:defaultapps`), já que o Windows 10 e 11 exigem confirmação manual do usuário.
- **Detecção de status:** Lê os valores `UserChoice\ProgId` de `http` e `https` em `HKCU` e atualiza automaticamente o status quando a janela do Spark volta a receber foco.

### Linux
- **Arquivo `.desktop` (`src-tauri/resources/linux/spark.desktop`):** Os pacotes `.deb` e `.rpm` instalam um arquivo `.desktop` com `Exec={{exec}} %u`, `Categories=Network;WebBrowser;` e `MimeType=x-scheme-handler/http;x-scheme-handler/https;`.
- **AppImage / execução portátil (`src-tauri/src/default_browser/linux.rs`):** Se nenhum arquivo `.desktop` instalado for encontrado, o Spark cria uma entrada do usuário em `~/.local/share/applications/org.spark.browser.desktop` apontando para `APPIMAGE` (quando definido) ou para o executável atual.
- **Status e configuração:** Consulta e define o navegador padrão via `xdg-settings` (`default-web-browser`), usando `xdg-mime` (`x-scheme-handler/http`, `x-scheme-handler/https`) como reforço/fallback.

## Isolamento em Testes

Quando executado em `cfg!(test)` ou com o identificador `org.spark.browser.native-tests`, `default_browser::supported` retorna `false`, garantindo que testes automatizados nunca alterem as associações de navegador do sistema operacional.
