# 🪟 Customização do Fundo das Janelas e Superfícies

> 🌍 **Idioma:** [English](../../en/features/window-appearance.md) | **Português (pt-BR)**

O Spark Browser oferece controle abrangente sobre a superfície visual e transparência das janelas flutuantes, diálogos, popovers, gavetas e da página Nova Guia (como **Configurações do Navegador**, **Configurações Rápidas**, **Personalizar Nova Guia**, a barra de pesquisa, os cartões de atalho e os widgets da Nova Guia, **Gerenciador de Extensões** e as **Gavetas de Histórico e Downloads**).

---

## 1. Estilos Visuais

Os usuários podem escolher entre três estilos de superfície em **Configurações → Aparência e disposição**:

### ⬛ Fosco (Sólido)
- Oferece uma superfície completamente opaca e uniforme (`#18181b` no modo escuro; `#ffffff` no modo claro).
- Desativa o desfoque de fundo para usuários que preferem superfícies planas e de alto contraste sem transparência.

### 💧 Vidro
- Janelas flutuantes e menus usam uma base preta translúcida no tema escuro e branca translúcida no tema claro. Uma borda fina e uniforme define o contorno.
- As Configurações em aba usam um fundo liso, preto ou branco, de acordo com o tema. A paleta do Spark continua colorindo os controles e as seleções.
- As superfícies flutuantes usam um desfoque mais leve que o do Gelo.
- **Ajustável:** Acompanha os controles de opacidade e desfoque abaixo.
- **Tipo de vidro:** Com Vidro selecionado, uma segunda opção escolhe **Normal** (o visual acima) ou **Vidro líquido**: superfície mais transparente e levemente tingida, com desfoque forte, cores realçadas, borda brilhante e reflexos internos que captam a luz. Os dois acompanham os controles de opacidade e desfoque.

### ❄️ Gelo
Um desfoque forte, próximo do visual fosco do desktop COSMIC:
- **Tonalidade Translúcida:** Utiliza uma superfície base semitransparente (`rgba(22, 22, 28, var(--modal-surface-opacity))` no modo escuro; `rgba(255, 255, 255, var(--modal-surface-opacity))` no modo claro).
- **Desfoque Profundo:** Aplica `backdrop-filter: blur(var(--modal-surface-blur)) saturate(160%)` acelerado por hardware, que difunde o conteúdo atrás da janela (páginas da web, papel de parede ou janelas do desktop).
- **Elevação Suave:** Uma borda sutil e sombras ambientes profundas garantem a legibilidade.

O valor salvo do Gelo continua sendo `frosted`, então a escolha feita em versões anteriores é mantida.

---

## 2. Controles e Configuração

As Configurações rápidas têm contornos mais marcados e rótulos com maior contraste nos dois temas. As opções selecionadas usam a cor de destaque da paleta atual.

Em **Configurações rápidas**, selecione **Barra superior** ou **Lateral direita** em **Posição da barra de ações**. O Spark memoriza essa escolha independentemente da disposição das abas. Use **Botões da barra** para escolher quais ações aparecem nas duas posições. Para reorganizá-las, segure um botão por meio segundo e arraste. Na lateral direita, a engrenagem fica no rodapé e os outros botões podem ser rolados quando há pouco espaço.

Os controles da superfície das janelas estão disponíveis em **Aparência e disposição** nas Configurações:

1. **Estilo do fundo das janelas (`settings.window_surface_style`)**:
   - Alternância rápida entre **Fosco**, **Vidro** e **Gelo** (Fosco vem ativado por padrão).
   - **Tipo de vidro (`settings.glass_variant`)**: aparece só com Vidro selecionado; escolha **Normal** (padrão) ou **Vidro líquido**.
2. **Opacidade do fundo das janelas (`settings.window_surface_opacity`)**:
   - O controle define a opacidade do fundo de **30%** a **100%**. Em 100%, Vidro, Vidro líquido e Gelo ocultam totalmente o conteúdo atrás do painel.
   - Valor padrão: **70%**.
3. **Desfoque das janelas (`settings.window_surface_blur`)**:
   - Ajusta o raio de difusão do desfoque de **0 px** a **32 px** (apenas Vidro e Gelo).
   - Valor padrão: **20 px**.
4. **Aplicar estilo às barras do navegador**:
   - Aplica o fundo escolhido à barra horizontal de guias, à barra lateral esquerda, à barra de endereços e à barra de ações nas duas posições. Vidro e Gelo seguem os controles de opacidade e desfoque. A opção começa desligada.
   - O Vidro líquido mantém o contorno nas bordas expostas. O brilho é interrompido onde duas barras do navegador se encostam.
   - Em uma janela restaurada, o Vidro líquido também contorna todo o navegador.
5. **Desfoque atrás de diálogos (`settings.background_blur_c21c`)**:
   - Controla o desfoque separado aplicado ao plano de fundo da tela inteira quando um diálogo modal está aberto (0 a 24 px).

---

## 3. Persistência e Compatibilidade Multiplataforma

- **Painéis nativos.** Quando um painel translúcido precisa desfocar uma página exibida em outra webview, o Spark usa uma imagem temporária da página visível. Isso vale para a Barra de Comandos, barra de endereços centralizada, sugestões, pesquisa de guias, recursos, downloads de vídeo, configurações rápidas, configurações, extensões, ferramentas e downloads. A imagem fica na memória durante a sessão do painel. A Barra de Comandos limita o desfoque da janela ao painel e aplica o Desfoque atrás de diálogos separadamente. Em 100% de opacidade e com o desfoque de diálogos desligado, esses painéis dispensam a captura.

- **Persistência:** O Spark mantém os controles de fundo das janelas e a opção das barras do navegador entre sessões. As janelas abertas do mesmo perfil compartilham essas escolhas.
- **Multiplataforma:** O Vidro usa CSS para a superfície translúcida e o desfoque. A parte do fundo que uma WebView consegue desfocar depende do motor de renderização e das superfícies que ele compõe juntas.

