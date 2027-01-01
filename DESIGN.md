# Design do Volti

Uma janela de ferramenta, para bater o olho e fechar. Ela tem a calma de um bloco de notas e os hábitos do Windows 11.

- **Janela:** 328 unidades de largura, ao lado do relógio. Uma linha no topo diz o que fazer. Embaixo, uma linha por aparelho. Sem caixas, sem rodapé e sem informação repetida.
- **Lista:** cresce com os aparelhos, até dez. Depois disso ela rola, com meia linha à mostra para avisar que há mais, e a linha do topo fica parada. Quem precisa de carga vem primeiro, depois o nível mais baixo, e o que está desligado fica no fim. A ordem não muda com a janela aberta.
- **Aparelho aberto:** as opções aparecem embaixo da linha dele, presas por um fio, como uma pasta numa lista de notas.
- **Ajustes:** uma linha por ajuste, separadas por um fio. Escolha com mais de duas opções abre um menu do próprio Windows, claro ou escuro conforme o tema.
- **Cor:** a bateria é neutra. Vermelho só quando é hora de carregar: o nível passou do limite ou a bateria acaba hoje. Cinza é leitura antiga. O destaque do tema serve para chaves, limite e foco, nunca para bateria. Os testes medem o contraste dos oito temas.
- **Letra:** Segoe UI. 13 para nomes e ajustes, 12 para detalhes e 15 para a porcentagem. Semibold de 13 só no pedido de carga e no título dos ajustes.
- **Desenho do aparelho:** traço fino que enche de baixo para cima, igual na janela e perto do relógio, nítido em 16 pixels.
- **Nível aproximado:** controle que só informa quatro degraus mostra a palavra ("Médio"). Nunca um número inventado, e sem limite para escolher.
- **Ícone perto do relógio:** branco na barra escura, preto na clara, vermelho para carregar e cinza para leitura antiga. O número é opção.
- **Foco:** anel na cor de destaque, que só aparece com o teclado. Tudo funciona por teclado e leitor de tela.
- **Sem animação:** abre pronta, em um quadro.
- **Texto:** frase curta, na língua do dia a dia ("Carregue o G915 TKL hoje"). Previsão em dia da semana ou em semanas, sem falsa precisão. Todo texto existe em português, inglês e chinês, e os testes conferem se cabe.

Para ver todos os estados sem abrir o programa, diga uma pasta e rode os testes: `$env:VOLTI_PICTURES = "$pwd/target/pictures"; cargo test pictures`.
