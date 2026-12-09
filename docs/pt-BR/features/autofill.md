# Preenchimento automático

[English](../../en/features/autofill.md)

Abra **Configurações → Preenchimento automático e senhas**. A seção abre numa lista, como em outros navegadores: **Gerenciador de senhas** (o [cofre de logins](./password-manager.md)), **Pagamentos** e **Dados de contato**.

Tudo aqui fica no mesmo cofre criptografado das senhas. Você o cria e desbloqueia uma vez; o [gerenciador de senhas](./password-manager.md) explica como.

## Pagamentos

Salve cartões para preencher na hora de pagar. Um cartão tem número, nome impresso, mês e ano de validade e um apelido opcional.

- **O código de segurança (CVV/CVC) nunca é salvo.** Você o digita no site a cada vez.
- A lista mostra só o apelido (ou a bandeira) e os **quatro últimos dígitos**, nunca o número inteiro.
- **Abrir um cartão pede que você prove quem é**, toda vez: a senha mestra ou o Windows Hello, como ao abrir uma senha. Quem confere a prova é o backend. Um cartão aberto e sem uso da janela por cinco minutos se fecha sozinho.
- O número precisa ter de 12 a 19 dígitos e passar na verificação do cartão (Luhn); espaços e traços são ignorados. Mês e ano são obrigatórios.
- Até 200 cartões.

## Dados de contato

Salve nomes, e-mails, telefones e endereços. Todos os campos são opcionais, mas ao menos um precisa estar preenchido, e o e-mail precisa parecer um e-mail. Os dados de contato abrem junto com o cofre (sem confirmação extra), porque são bem menos sensíveis que um cartão ou uma senha. Até 200.

## Preenchendo nas páginas

Clique em um campo de login, cartão ou contato e o Spark lista o que combina embaixo dele. Escolha um item com o mouse (ou ↓ e Enter) e o formulário é preenchido.

A lista, e a pergunta se você quer salvar o que digitou, são **desenhadas pelo Spark por cima da página, não dentro dela**. O site não consegue lê-las, desenhar por cima, escondê-las nem clicar nelas por você. Um clique nelas só vale depois que ficaram visíveis, no mesmo lugar, por meio segundo; assim, uma lista que acabou de aparecer ou que se moveu para baixo do ponteiro não pega um clique que era para a página.

- **Logins** aparecem no endereço para o qual foram salvos (`www.` conta como o mesmo endereço). Logins salvos para outro endereço do mesmo site (um salvo para `example.com` em `login.example.com`, ou o contrário) vêm por último, sob **Salvos para outros endereços deste site**, cada um marcado com **Salvo para example.com**, para que preencher um deles seja uma escolha consciente: um subdomínio tomado por outra pessoa não recebe as senhas do site sem você perceber. Logins nunca aparecem em endereços parecidos, nunca em outros sites que só compartilham um sufixo público como `github.io` ou `co.uk` (o Spark usa a Public Suffix List), e nunca na versão `http://` simples de um site salvo com `https://`. Clique no campo de usuário ou de senha.
- **Cartões** aparecem nos campos de número, nome e validade. O código de segurança nunca é preenchido: digite você mesmo. Mês e ano preenchem tanto listas (select) quanto campos `MM/AA` ou `MM/AAAA`.
- **Dados de contato** aparecem nos campos de nome, e-mail, telefone e endereço.
- **Só campos que você vê são preenchidos.** Além do campo em que você clicou, o Spark só preenche os campos do mesmo formulário que estão na tela: grandes o bastante, dentro da janela, não escondidos nem transparentes, e sem nada por cima no meio deles. Um site não consegue colocar campos invisíveis com nome de telefone ou endereço e receber dados que você nunca viu serem preenchidos. Um campo mais abaixo no formulário que esteja fora da janela fica vazio: role até ele e escolha de novo.
- A lista mostra só títulos (um e-mail, `Visa •••• 4242`), nunca uma senha nem um cartão inteiro, e o site nunca os recebe. O que preenche o formulário vem do Spark depois que você escolhe, e o Spark só preenche um item que estava na lista que ele acabou de mostrar para aquela página. O script dentro da página só conta ao Spark qual campo está com o foco, onde ele está e quais teclas você aperta nele; ele não consegue escolher um item, desbloquear o cofre nem responder à pergunta de salvar. Ele mantém o segredo, os manipuladores e as funções que dizem se um campo está visível e escrevem nele longe do código do próprio site, que não consegue trocá-las para fazer um campo escondido parecer visível nem para ver um valor antes de ele chegar ao campo.
- Pelo teclado, ↓ e ↑ percorrem a lista e Enter escolhe o item destacado (também só depois de a lista ficar visível por meio segundo). Esc fecha a lista.
- Com **Usar o Windows Hello ao mostrar ou copiar senhas** ligado (veja o [gerenciador de senhas](./password-manager.md)), preencher um login ou um cartão pede o Windows Hello toda vez. Dados de contato nunca pedem.
- **Cofre bloqueado:** a lista avisa. Com o Windows Hello ela oferece **Desbloquear com o Windows Hello**; senão, desbloqueie nas Configurações.
- **Bloqueio por inatividade:** montar a lista e olhar um formulário enviado não contam como uso do cofre (uma página pode focar seus campos ou enviar um formulário sozinha), então nenhuma página consegue impedir o cofre de bloquear depois do tempo de inatividade. Escolher um item da lista conta.
- Caixas de busca, outros quadros dentro de uma página (como iframes de pagamento) e as páginas do próprio Spark não são preenchidos. Só a página em que você está: se você for para outro site antes de escolher, nada é preenchido.
- O texto da lista segue o idioma do seu sistema, não o idioma escolhido no Spark.

### Salvando o que você digita

Envie um cadastro, um login, um pagamento ou um endereço e o Spark pode perguntar, numa barra que ele desenha no canto superior direito da página: **Salvar a senha de example.com?**, **Atualizar a senha de example.com?**, **Salvar o cartão Visa •••• 4242?** ou **Salvar estes dados de contato?**. Nada é salvo até você clicar em **Salvar** (ou **Atualizar**).

- Ele só pergunta com o cofre **desbloqueado**, nunca em janela privada, e não quando o mesmo login ou cartão já está salvo. Uma senha diferente oferece **Atualizar**, mas só para um login salvo para esse mesmo endereço: uma senha trocada em `login.example.com` é oferecida como um login novo lá, e a salva para `example.com` nunca é sobrescrita a partir de outro endereço.
- Um cartão só é oferecido com número válido (checksum) e validade; o código de segurança nunca é lido. Dados de contato precisam de endereço ou telefone e de ao menos três campos preenchidos.
- Se o envio levar a outra página do mesmo site, a pergunta é feita lá (por até 90 segundos). Ela fecha quando você vai para outro site e depois de 90 segundos.
- **Agora não** impede essa mesma pergunta para aquele site até o Spark reiniciar.

### Os interruptores

Abaixo da lista, nas Configurações:

- **Oferecer preenchimento de formulários** (ligado por padrão) liga ou desliga tudo isso.
- **Permitir preenchimento automático em janelas privadas** (desligado por padrão). Ligado, uma **nova** janela privada leva uma **cópia somente leitura** do cofre criptografado: você o desbloqueia lá (Windows Hello pela lista, ou a senha mestra nas Configurações dela) e pode preencher, mas nunca adicionar, editar nem apagar. A cópia some junto com a janela. Janelas já abertas não mudam.

## Fora do escopo

- **Aliases de e-mail** (endereços que encaminham para o seu e-mail) dependem de um serviço online que o Spark não mantém, então não são oferecidos.

## Testes

```
node tools/testing/native-smoke.mjs --case autofill
node --test tests/autofill-roles.test.mjs
```

`autofill` preenche um login, um cartão e um contato numa página real clicando na lista do próprio Spark, e confere os casos acima (outro site, caixa de busca, cofre bloqueado, Esc, interruptor desligado, campos escondidos, cobertos, recortados e transparentes deixados vazios mesmo quando a página falsifica a visibilidade deles), que nada é desenhado dentro da página e as perguntas de salvar (salvar, já salvo, Agora não). `autofill-roles` cobre como os campos são reconhecidos e `autofill-hardening` o que o script da página pode e não pode fazer.

## Armazenamento

Cartões e dados de contato ficam na tabela `vault_records`, criptografados um a um com a chave do cofre (AES-GCM, como os logins). Eles vão aonde o cofre vai: o cofre só sai do computador quando você escolhe e só dentro de um backup criptografado: arquivos de backup e backups no GitHub o levam com **Incluir senhas, cartões e contatos** ligado (desligado por padrão), e a sincronização só enquanto o grupo **Senhas e cofre** está ligado (desligado por padrão); os dois exigem a criptografia dos backups com uma senha própria, então uma cópia fora do computador fica trancada duas vezes. Os backups locais na pasta de dados do próprio Spark o mantêm, ainda criptografado pela senha mestra. Uma janela privada só os recebe com **Permitir preenchimento automático em janelas privadas**, como cópia somente leitura. Detalhes: [gerenciador de senhas](./password-manager.md) e a [revisão de segurança](../security/account-containers-vault-review.md).
