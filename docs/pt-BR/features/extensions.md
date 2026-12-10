# Extensões (Suporte a WebExtensions do Chrome)

No Windows, o Spark Browser pode carregar extensões do Chrome pelo WebView2; a compatibilidade depende do mecanismo e da extensão. No Linux, a instalação e o gerenciamento ainda não estão disponíveis e retornam um erro.

---

## Funcionalidades

* **Painel de Extensões:** Use o botão da barra para abrir o painel sobre a página atual. Ele segue o desfoque de fundo do Vidro Líquido e fecha com Esc, um clique fora ou o botão de fechar.
* **Instalação em 1-Clique na Chrome Web Store:** Ao navegar em qualquer extensão na `chromewebstore.google.com`, um botão interativo **`[🧩 Instalar no Spark]`** aparece automaticamente no Omnibox. Um clique baixa, valida e ativa a extensão na hora.
* **"Usar no Chrome" na loja:** Quando uma página da Chrome Web Store (`chromewebstore.google.com`, ou `chrome.google.com/webstore`) pede um pacote ao serviço de atualização da loja, o Spark assume o download, confere o pacote e então pergunta, como o Chrome, com o nome da extensão e a lista do que ela pode acessar. Nada é instalado até escolher **Adicionar extensão**. Qualquer outro download `.crx`, de qualquer outro site, continua um download comum e nunca é instalado sozinho.
* **Instalador da Chrome Web Store (Manual):** Cole qualquer URL da Chrome Web Store ou o ID de 32 caracteres da extensão no painel de Extensões para baixar, descompactar e instalar diretamente.
* **Instalador de Arquivos (.zip / .crx):** Instale extensões empacotadas diretamente a partir de arquivos `.zip` ou `.crx` locais (formato CRX3).
* **Só pacotes assinados:** Todo `.crx` precisa ser um pacote CRX3 com assinaturas válidas e cujo ID corresponda à chave do desenvolvedor, a mesma verificação que o Chromium faz. Pacotes da Chrome Web Store também precisam trazer a assinatura da própria loja (a chave de publicação dela, como o Chromium exige) e ser a extensão pedida, e a cópia instalada só é substituída depois que o novo pacote passa na verificação. Arquivos CRX2 antigos são recusados. Um `.zip` não tem assinatura e é tratado como uma pasta descompactada que você escolheu.
* **Pacotes compatíveis com o motor:** O Spark pede à Chrome Web Store o pacote mais novo que suporta a versão do Chromium do WebView2 Runtime instalado, lida do próprio runtime (se não der para ler, usa 130). Uma extensão cujo `minimum_chrome_version` é mais novo que o runtime é recusada antes da instalação, com uma mensagem que cita as duas versões e pede para atualizar o WebView2 Runtime. Toda instalação, ativação ou remoção que falha vai para o log de erros com o que foi pedido.
* **Mesmo ID do Chrome:** Uma extensão da Chrome Web Store, ou de um `.crx` assinado, mantém o ID do pacote: o Spark grava a chave do desenvolvedor, tirada da assinatura do pacote, no `manifest.json` instalado como `key`, substituindo qualquer `key` que o pacote trouxesse. Assim, sites que conversam com a extensão (`externally_connectable`), logins que voltam para `https://<id>.chromiumapp.org` e códigos que esperam o próprio ID funcionam como no Chrome. Um `.zip` ou uma pasta sem `key` é instalado numa pasta com nome fixo, ligado à origem, então instalá-lo de novo substitui a cópia e mantém os dados em vez de criar outra.
* **Nomes no seu idioma:** Nomes, descrições e títulos de ação escritos como `__MSG_nome__` são lidos de `_locales/<local>/messages.json` da extensão, como no Chrome: primeiro o idioma e a região da interface (`pt_BR`), depois o idioma (`pt`) e por fim o `default_locale` do manifest. Os nomes das mensagens não diferenciam maiúsculas, e um nome desconhecido aparece como está escrito.
* **Extensões Descompactadas:** Carregue pastas de extensões descompactadas diretamente do disco. Arquivos e pastas vinculados dentro dela (links simbólicos e junções) são copiados como aquilo para que apontam; um vínculo para uma pasta acima dela é recusado.
* **Atualizações automáticas:** Como no Chrome, um minuto depois de abrir e depois a cada cinco horas, o Spark pergunta à Chrome Web Store se cada extensão instalada por ela tem uma versão mais nova para a versão do Chromium do motor. Uma versão mais nova é baixada, verificada como numa instalação nova e colocada no lugar da cópia instalada, mantendo os dados dela e se estava ligada ou desligada. Uma verificação ou atualização que falha vai para o log e a cópia instalada continua. O Spark registra de onde cada extensão veio: só as instaladas pela loja (pela página dela, pelo painel de Extensões ou por um backup) são atualizadas e restauradas a partir dela. Extensões de `.zip`, arquivo `.crx` ou pasta não são atualizadas automaticamente, mesmo quando o manifest tem uma `key` que lhes dá um id da loja: instale-as de novo. Extensões instaladas antes de o Spark registrar isso são identificadas pelo nome da pasta, como antes. As verificações enviam à loja os ids e versões dessas extensões, como o Chrome faz; **Atualizar extensões automaticamente**, no rodapé do painel de Extensões (ligado por padrão), as desliga.
* **Substituição segura:** Instalar uma extensão que já está instalada (uma atualização, ou o mesmo `.zip` ou pasta de novo) primeiro copia os arquivos novos ao lado dos instalados, depois troca as pastas e devolve a cópia antiga se a troca falhar, então uma atualização que falha nunca deixa uma extensão escrita pela metade. Sobras de uma troca interrompida são limpas na instalação seguinte. Depois, cada perfil aberto (pasta padrão, workspaces isolados, contêineres de conta, abas privadas) que roda a extensão carrega a versão nova, mantendo os dados dela, e não só o perfil da aba ativa.
* **Instalação Persistente:** Extensões instaladas são salvas na pasta de dados do navegador e registradas no banco SQLite local, mantendo-se ativas após reinicializações.
* **Popups das ações:** Para uma extensão que declara `action`, `browser_action` ou `page_action` com um `default_popup`, o botão de abrir popup no painel de Extensões mostra o popup como o Chrome: numa pequena janela sem borda abaixo do botão de Extensões da barra, carregando `chrome-extension://<id>/<popup>` no perfil da aba ativa, então o popup tem as APIs de extensão e o mesmo armazenamento da extensão que roda ali. A janela assume o tamanho do conteúdo (entre 25 × 25 e 800 × 600 pixels, como no Chrome), acompanha mudanças de tamanho e fecha quando a página chama `window.close()` ou outra janela vai para a frente; diálogos abertos pelo popup o mantêm aberto. Links abertos pelo popup vão para uma nova aba. Os ícones das extensões ainda não ficam fixados na barra.
* **Opções e páginas de extensão em abas:** Uma extensão com página de opções (`options_ui.page` ou `options_page`) mostra um botão Opções no painel de Extensões, que abre `chrome-extension://<id>/<opções>` numa nova aba. Abas, a barra de endereços e links (inclusive links e `window.open` de páginas de extensão) abrem páginas de extensões instaladas e ligadas; páginas de outras extensões continuam bloqueadas. A lista dessas extensões fica em memória e é carregada ao iniciar, então abas restauradas numa página de extensão a abrem. Uma aba numa página de extensão mostra e guarda o endereço `chrome-extension://` dela. Como no Chrome, páginas de extensão não são barradas pelo bloqueador de pop-ups: `chrome.tabs.create` e `window.open` numa página de extensão abrem uma nova aba mesmo sem clique, como uma página de boas-vindas depois da instalação. `chrome.tabs.create` ainda não passa a nova aba para o callback, porque a aba é criada pelo Spark e não pelo WebView2.
* **Todos os perfis em sintonia:** Cada pasta de dados (a padrão, workspaces isolados, contêineres de conta e abas privadas) é um perfil separado do WebView2, com sua própria lista de extensões. Instalar, ligar, desligar e remover uma extensão vale para todos os perfis abertos, e um perfil é alinhado à lista instalada quando uma aba dele é criada: o que falta é adicionado, o que está ligado ou desligado é ajustado como registrado e o que o Spark desinstalou é removido. As extensões internas do próprio WebView2 (como o leitor de PDF) nunca são mexidas: só saem os IDs que o Spark tirou. Um passo que falha num perfil vai para o log com o perfil e o passo e não impede os outros.
* **Ícones:** O painel mostra o maior ícone de `icons` no manifest que possa ser exibido, e depois o `default_icon` da ação, sejam quais forem os tamanhos que a extensão lista. O tipo da imagem vem do conteúdo do arquivo, como no Chromium, então ícones PNG, JPEG, GIF, WebP, ICO, BMP e SVG aparecem, mesmo com outro nome de arquivo. Só são lidos arquivos de até 1 MiB dentro da pasta da extensão.
* **O que ainda não funciona:** O WebView2 dá às extensões as APIs do Chrome, mas algumas agem sobre partes do navegador que o Spark ainda não tem. Uma extensão que pede uma delas mostra **Funciona em parte no Spark** no painel de Extensões, com uma linha para cada: opções no menu do botão direito (`contextMenus`), atalhos de teclado (`commands`), painel lateral (`sidePanel` ou `side_panel`), botão na barra de ferramentas que responde a cliques em vez de abrir um popup (uma `action` sem `default_popup`), entrar pela conta do navegador (`identity`) e conversar com um programa instalado no computador (`nativeMessaging`), cujos hosts se registram no Chrome ou no Edge. A extensão ainda é instalada e o resto dela funciona.
* **Ativar / Desativar / Remover:** Controle total do ciclo de vida para ligar/desligar extensões ou desinstalá-las completamente. Uma extensão removida sai da lista na hora. Se o motor ainda segura a pasta dela, a pasta é apagada na próxima abertura, junto com qualquer outra pasta de extensão que nenhuma extensão instalada usa. Quando ligar ou desligar uma extensão falha, o painel recarrega a lista para mostrar o que está realmente registrado.
* **Disponibilidade por plataforma:** A integração nativa usa WebView2 no Windows. O suporte a Linux ainda está planejado.

---

## Como Instalar uma Extensão

### 1. Em 1-Clique pela Chrome Web Store (Recomendado)
1. Navegue até a página de qualquer extensão na Chrome Web Store (ex: `https://chromewebstore.google.com/detail/...`).
2. O botão **`[🧩 Instalar no Spark]`** aparecerá diretamente dentro da barra de endereços (Omnibox).
3. Dê 1 clique: o Spark baixa e ativa a extensão imediatamente, e uma notificação toast confirma a instalação.

### 2. Pela Janela de Extensões
1. Clique no ícone de **Extensões** (peça de quebra-cabeça) na barra superior.
2. No campo de texto, cole a URL da Chrome Web Store ou o ID de 32 caracteres.
3. Clique em **Instalar**. A extensão será baixada, validada, extraída e ativada automaticamente.

### 3. A Partir de Arquivo .zip ou .crx
1. Clique em **Carregar .zip / .crx** na janela de Extensões.
2. Selecione o arquivo no gerenciador de arquivos.
3. O Spark extrairá o pacote em uma pasta gerenciada e ativará a extensão.

### 4. Carregar Descompactada
1. Clique em **Carregar Descompactada**.
2. Selecione a pasta que contém o arquivo `manifest.json`.
3. A extensão aparecerá na lista de instaladas.

---

## Arquitetura Técnica Multiplataforma

* **Windows:** Utiliza a interface nativa `ICoreWebView2Profile7` (`AddBrowserExtension`) do Microsoft Edge WebView2, que executa background workers, injeção de content scripts e suporte a APIs de WebExtensions do Chromium.
* **Linux:** A instalação e o gerenciamento de extensões não estão disponíveis. A interface não pede a lista de extensões, e o painel de Extensões informa isso, com os controles de instalação desabilitados. A proposta para WebKitGTK está descrita em [linux-extensions-guide.md](../architecture/linux-extensions-guide.md).


Importações de arquivo são limitadas a 64 MiB compactados, 32 MiB por entrada, 128 MiB extraídos no total e 2.048 entradas. Um arquivo com uma entrada que sairia da pasta da extensão (um caminho absoluto, uma unidade ou uma pasta `..`) é recusado inteiro, com a entrada citada no erro; dois pontos dentro de um nome de arquivo, como `jquery..min.js`, são mantidos.
