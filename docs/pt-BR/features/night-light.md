# Luz noturna

**Configurações → Aparência e disposição → Luz noturna** escurece a janela do Spark para a tela ficar menos clara. Vem **desligada por padrão**.

## O que ela cobre

O véu fica sobre toda a janela do navegador: sites, vídeos (inclusive em tela cheia), abas, barras e menus. O mouse passa através dele, e as páginas não são modificadas. Todas as janelas do navegador no perfil recebem o efeito.

Ela **não** cobre a janela flutuante de vídeo, as janelas pop-up dos sites, os diálogos do sistema nem outros programas. Janelas privadas rodam em um processo separado e não herdam a configuração.

## Opções

- **Tonalidade:** o preto, que é o padrão, apenas escurece. Âmbar, laranja, vermelho ou qualquer outra cor também tingem a tela. Um véu colorido reduz um pouco o contraste em intensidades altas.
- **Intensidade:** de 0 a 80%. O limite mantém a tela legível.
- **Horário:** três modos, cada um guardando os próprios horários e intensidades.
  - *Diário:* um início, um fim e uma intensidade.
  - *Por dia da semana:* um período por dia, que pode ser desligado.
  - *Faixas:* até 8 faixas. Onde houver sobreposição, vale a intensidade mais forte; elas não se somam.
- Um fim antes do início vai até o dia seguinte, e o período pertence ao dia em que começa. Horários iguais valem por 24 horas.
- **Transição gradual:** de 0 a 60 minutos (10 por padrão). A rampa começa no horário marcado, então a intensidade total chega esses minutos depois. Ela também vale no fim e entre faixas.
- **Ligar agora / Desligar agora:** vale na hora e dura até a próxima mudança do horário; sem nada programado, até você desfazer. Ligada fora do horário, usa a intensidade do modo *Diário*. Editar o horário descarta essa escolha.

Mover um controle de intensidade ou escolher uma tonalidade mostra o resultado por alguns segundos, mesmo fora do horário.

## Como funciona

As páginas ficam em webviews nativas que cobrem a interface, então um filtro em HTML não consegue escurecê-las. O véu é nativo:

- **Windows:** uma janela em camadas, que deixa os cliques passarem, pertencente a cada janela do navegador ([`windows.rs`](../../../src-tauri/src/window/night_light/windows.rs)). Por pertencer à janela, fica acima somente dela e é fechada junto. A cada atualização, o Spark pergunta ao Windows quais véus a janela tem, mantém no máximo um e os destrói quando nenhum é necessário. Ela acompanha os eventos de mover, redimensionar, escala e foco.
- **Linux:** uma área de desenho que não captura o ponteiro, no topo do overlay GTK da janela ([`linux_layout.rs`](../../../src-tauri/src/window/linux_layout.rs)). Ainda não foi testada em uma máquina Linux.

As regras estão em [`night-light-schedule.js`](../../../src/lib/services/night-light-schedule.js). Só a janela principal executa o relógio; ela envia cor e intensidade ao lado nativo (`set_night_light`), que as guarda em memória e as desenha em todas as janelas do navegador. As outras janelas alteram as configurações pelo armazenamento compartilhado.

## Armazenamento

As configurações são salvas neste dispositivo, por perfil, e não entram nos backups nem na sincronização.
