# Checklist de Testes no Linux — Spark 0.1.7

Lista de funcionalidades, melhorias e correções adicionadas desde a `v0.1.6` que ainda precisam ser testadas no **Linux (WebKitGTK / GTK / Wayland e X11)**.

---

## 1. Prioridade alta — Comportamento nativo (WebKitGTK / GTK)

- [ ] **Desfoque no pop-up das Configurações e Configurações rápidas (`backdrop.rs` + WebKitGTK/Cairo):**
  - Em **Vidro**, **Vidro líquido** e **Gelo**, abrir as **Configurações rápidas** e o **pop-up das Configurações** com **Desfoque das janelas** e/ou **Desfoque atrás de diálogos** acima de `0 px`.
  - Confirmar que a página atrás desfoca de verdade (sem ficar nítida atravessando), que os sliders atualizam o desfoque em tempo real e que redimensionar a janela não deixa a captura desalinhada.
- [ ] **WhatsApp (Pop-up e Lateral):**
  - Modo **Pop-up** (`780 × 700`): verificar posicionamento à direita abaixo da barra, se não corta horizontalmente e a aparência das bordas no GTK.
  - Modo **Lateral**: verificar alinhamento sem folgas/cortes (com e sem cantos arredondados) e testar **redimensionar arrastando a borda esquerda** (largura padrão `520 px` e persistência ao reabrir).
- [ ] **Painel Proteção (escudos por site):**
  - Abrir nos modos Fosco, Vidro, Vidro líquido e Gelo (confirmar contraste e que a página atrás não atravessa sem leitura).
  - Testar interruptor por site, contador de bloqueios, **Bloquear scripts**, **Bloquear impressões digitais**, **Bloquear cookies (terceiros / todos)**, seção **Listas de filtros** e atalho **Configurações globais**.
  - Testar **Esqueça de mim quando fechar este site** (no Linux a limpeza automática via WebView2 não existe e deve apenas registrar `Info` no log, sem quebrar nem gerar erro).
  - Fechar e reabrir o Spark para confirmar que **Adblock** e **Auto skip ads** continuam salvos.
- [ ] **Botão de QR Code (barra de ações):**
  - Abrir em uma página `http://` ou `https://` e confirmar que o diálogo aparece **acima** da WebView da página ativa (sem ficar por baixo).
  - Testar **Copiar imagem** (clipboard no Wayland/X11) e **Salvar PNG** (diálogo nativo GTK).
- [ ] **Mídia (Volume e Picture-in-Picture):**
  - Testar em páginas com iframes/anúncios lentos se os controles de volume e PiP continuam funcionando sem travar a guia.
- [ ] **Modo Split (`Alt+S`):**
  - Apertar `Alt+S` (ou botão de split) várias vezes seguidas rapidamente para confirmar que não abre vários splits nem cria guias em branco.
- [ ] **Log de erros (`logs/spark-errors.log`):**
  - Alternar isolamento por workspace e passar o mouse nas guias (hover card) e verificar se não aparecem falsos `Error` no log.

---

## 2. Prioridade média — Visual, CSS no WebKitGTK e interações

- [ ] **Aplicar estilo às barras do navegador (Vidro / Vidro líquido / Gelo):**
  - Testar barra horizontal de guias, barra de endereços, **barra de favoritos**, barra lateral esquerda e **barra de ações na lateral direita**.
  - Verificar contraste de texto, contorno na janela restaurada e ausência de linhas brilhantes onde as barras se encostam (incluindo entre barra de endereços e barra de favoritos).
- [ ] **Barra de ações na lateral direita (Configurações rápidas):**
  - Alternar entre **Barra superior** e **Lateral direita**, reordenar botões segurando 0,5 s e arrastando, e confirmar que a engrenagem fica fixa no rodapé com rolagem nos demais botões em janelas baixas.
- [ ] **Paleta de cores personalizada (`<input type="color">` no overlay de Configurações):**
  - Clicar no botão arco-íris `+` em **Configurações → Aparência e disposição → Paleta de cores** e confirmar que o seletor de cor nativo do GTK abre normalmente dentro da WebView overlay.
  - Testar cores claras e escuras e verificar atualização ao vivo no navegador, na Nova guia e no contraste do texto ativo.
- [ ] **Nova guia (`spark://newtab`):**
  - Confirmar que barra de busca, atalhos, widgets e **Personalizar nova guia** acompanham Fosco, Vidro, Vidro líquido, Gelo, opacidade, desfoque e cor personalizada.
- [ ] **Histórico (guia `spark://history` e Pop-up):**
  - Na guia: rolar para baixo nos modos Vidro / Vidro líquido e confirmar que o cabeçalho fixo não fica transparente sobre os itens.
  - Em ambos: rolar até perto do fim da lista e confirmar o **scroll infinito** carregando entradas antigas automaticamente.
  - No **Pop-up**: verificar contraste dos botões **Limpar tudo** e `×`, e a **animação deslizando da esquerda para a direita ao abrir e para a esquerda ao fechar**.
- [ ] **Menus suspensos (`<select>`) nas Configurações:**
  - Abrir **DNS sobre HTTPS** e **Retenção de histórico** nos temas escuro e claro para conferir a legibilidade do menu nativo no GTK.
- [ ] **Abas horizontais (modo compacto + overflow):**
  - Alternar **Modo compacto** e verificar a altura da barra horizontal (`38/28 px` vs `44/34 px`).
  - Abrir muitas abas em janela estreita e testar as setas `‹` / `›`, confirmando que os botões `+` e guia efêmera continuam sempre visíveis.
- [ ] **Workspaces:**
  - Trocar de workspace para verificar o destaque deslizando.
  - Definir o seletor de workspaces como **Flutuante** e confirmar que ele também some da barra lateral vertical.
- [ ] **Busca das Configurações e sugestões da barra de endereço:**
  - Verificar a animação elástica nas sugestões da barra de endereço (abrir/fechar).
  - Nas Configurações, verificar o ícone SVG da lupa alinhado com a barra vertical lateral e a animação elástica ao expandir/recolher.

---

## 3. Prioridade normal — Telas redesenhadas nas Configurações

- [ ] **Barra lateral de categorias das Configurações:** diminuir a altura da janela e confirmar que a lista de categorias rola normalmente até o final.
- [ ] **Perfis:** grade vertical de cards, avatar `68 px`, nome `16 px`, renomeação inline ao clicar no nome com ícone de lápis, botões **Abrir** / **Apagar** compactos na mesma linha e card **Padrão** com `"O perfil original"` sem divisória vazia no rodapé.
- [ ] **Desempenho:** seletor numérico com botões `−` e `+` em **Limite de abas residentes**.
- [ ] **Workspaces e tema / Contêineres de contas:** criação inline de contêineres, cards de workspace com faixa de cor, prévia ao vivo, seletor de ícones e paletas prontas.

---

# O que ainda não é suportado no Linux

Levantado em 04/12/2026 (Spark 0.1.9 em desenvolvimento, 0.2.0 no changelog), a partir da documentação e do código. **Os itens não foram testados um a um no app**, e a lista pode não estar completa.

> A seção 1 acima pede testes do **WhatsApp**, mas hoje os painéis de apps web aparecem só no Windows.

## Sem suporte (a funcionalidade não existe no Linux)

- [ ] **Extensões:** instalar, carregar pasta ou `.zip`, ligar/desligar, remover, popup, página de opções e atualização automática. O painel Extensões avisa e desabilita a instalação. Código: `src-tauri/src/extensions/linux.rs` e `ensure_supported` em `extensions/mod.rs`. Guia: `docs/pt-BR/architecture/linux-extensions-guide.md`.
- [ ] **Botão "Instalar no Spark" na Chrome Web Store:** continua aparecendo na barra de endereços, mas a instalação falha. **Corrigir junto com o suporte a extensões; apenas ocultar não resolve.** Código: `src/lib/components/titlebar/WebStoreInstallButton.svelte`.
- [ ] **Painéis de apps web (WhatsApp, Discord e ChatGPT):** botões e configurações ficam ocultos (`supportsWebApps` em `src/lib/services/web-apps.ts`).
- [ ] **Widget do Discord** (nova guia e barra lateral).
- [ ] **Modo Leitura:** só mostra a mensagem de que é exclusivo do Windows (`window/reader/mod.rs`).
- [ ] **Widget de localização** ("Usar localização atual" do clima): falta integração, por exemplo com o GeoClue.
- [ ] **Atualização automática do Spark:** só em releases Windows x64. No Linux é preciso instalar o pacote ou AppImage novo.
- [ ] **Aviso de atualização do motor web:** a detecção não está disponível.
- [ ] **Windows Hello / biometria:** o cofre de senhas e o bloqueio do app abrem só com senha.
- [ ] **SmartScreen (navegação segura):** não há verificação de reputação de sites nem substituto.
- [ ] **Mica / Acrylic** na aparência da janela.
- [ ] **Sombra da janela flutuante** do Picture-in-Picture.

## Suporte parcial

- [ ] **Escudo – contador:** só conta navegações bloqueadas, não cada requisição.
- [ ] **Escudo – parâmetros de rastreamento:** a limpeza em requisições `GET` e redirecionamentos não está disponível.
- [ ] **Global Privacy Control:** o cabeçalho `Sec-GPC` não é enviado.
- [ ] **Escudo – mudar opções:** mudar o escudo, o bloqueio de rastreadores ou a proteção contra impressão digital recria as páginas e perde o estado e o histórico delas.
- [ ] **"Esqueça de mim quando fechar este site":** os dados do site não são limpos; só registra `Info` no log (`privacy/forget_site.rs`).
- [ ] **Permissões de site:** captura de tela e outros tipos de pedido são negados; o diálogo mostra a origem da página, não a do quadro.
- [ ] **Downloads:** sem pausar e retomar. A conferência periódica que detecta download parado também é só do Windows.
- [ ] **Baixar vídeos:** só o quadro principal é examinado; players incorporados não são encontrados.
- [ ] **Mídia em quadros incorporados:** é informada apenas por aba.
- [ ] **Limite de processador (Recursos):** só baixa a prioridade, e só é desfeito reiniciando o navegador.
- [ ] **Limite de internet:** vale apenas para downloads do próprio navegador; a rede não é medida.
- [ ] **Modo jogo:** detecta só jogos da biblioteca Steam (não detecta tela cheia) e não baixa a prioridade do navegador.
- [ ] **Limpeza por idade:** cache e cookies/dados dos sites não podem ser limpos por idade; só com **Tudo**.
- [ ] **Menu do ícone na barra de tarefas:** `deb`/`rpm` têm só **Nova janela** e **Nova janela privada**; sem mais visitados nem fechadas recentemente. AppImage não tem o menu.
- [ ] **Wallpaper Engine:** não dá para seguir o que está em execução; só escolher um instalado pela Steam.
- [ ] **Papel de parede do sistema:** só GNOME, Budgie, Pantheon, Cinnamon, MATE, KDE Plasma e Xfce.
- [ ] **Posição das janelas no Wayland:** o monitor e a posição não são restaurados.

## Robustez e diagnóstico

- [ ] **Travamentos:** o log não registra onde cada thread está parada (`src-tauri/src/hang_stack.rs` é só Windows).
- [ ] **Interface travada:** a recuperação só pede para recarregar; não encerra o processo preso.
- [ ] **Falhas internas (panic):** os tratadores de sinais do GTK não têm barreira, então uma falha neles pode fechar o app.

## Dependências do sistema (funciona, se instaladas)

- `secret-tool` (`libsecret-tools`) com um Secret Service desbloqueado: senhas de backup/sincronização, Gmail e Spotify.
- `libpulse0` com PulseAudio ou PipeWire: áudio no fundo da nova guia.
