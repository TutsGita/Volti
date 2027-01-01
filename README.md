<p align="center">
  <picture><source media="(prefers-color-scheme: dark)" srcset="docs/hero-pt-dark.webp"><img src="docs/hero-pt-light.webp" alt="Volti. Tudo sem fio. Nada sem bateria. A janela do Volti ao lado do relógio do Windows lista teclado, mouse, controle, fones e headset, com o nível de cada um." width="816"></picture>
</p>

<p align="center">
  O Volti mostra a bateria de tudo que é sem fio ao lado do relógio do Windows<br>e diz o que carregar primeiro.
</p>

<p align="center">
  <a href="https://github.com/TutsGita/Volti/releases/latest"><picture><source media="(prefers-color-scheme: dark)" srcset="docs/download-pt-dark.webp"><img src="docs/download-pt-light.webp" alt="Baixar para Windows" width="248"></picture></a>
</p>

<p align="center">
  Grátis e de código aberto, para Windows 10 e 11<br>
  <a href="#aparelhos">Aparelhos</a> · <a href="#como-usar">Como usar</a> · <a href="#privacidade">Privacidade</a> · <a href="README.en.md">English</a>
</p>

<br>

<p align="center">
  <picture><source media="(prefers-color-scheme: dark)" srcset="docs/lasts-pt-dark.webp"><img src="docs/lasts-pt-light.webp" alt="Diz até quando dura. O Volti aprende o seu ritmo e mostra até que dia vai cada bateria: Galaxy Buds2 até sábado, Quantum 650 até quinta." width="816"></picture>
</p>

<p align="center">
  <picture><source media="(prefers-color-scheme: dark)" srcset="docs/game-pt-dark.webp"><img src="docs/game-pt-light.webp" alt="Avisa até dentro do jogo. Com 5%, o aviso aparece por cima do jogo, sem roubar o clique." width="406"></picture>
  <picture><source media="(prefers-color-scheme: dark)" srcset="docs/device-pt-dark.webp"><img src="docs/device-pt-light.webp" alt="Cada aparelho do seu jeito. Escolha quando avisar, o nome e se ele fica perto do relógio." width="406"></picture>
</p>

<p align="center">
  <picture><source media="(prefers-color-scheme: dark)" srcset="docs/themes-pt-dark.webp"><img src="docs/themes-pt-light.webp" alt="Oito temas. Ou igual ao seu Windows, claro ou escuro." width="816"></picture>
</p>

## Aparelhos

| Aparelho | Como o Volti lê | Conferido |
| --- | --- | --- |
| **DELUX M800 Mini** | Receptor USB | **Sim** |
| **JBL Quantum 650** | Receptor USB | **Sim** |
| Fones, caixas, teclados e mouses Bluetooth | Bateria informada ao Windows | Ainda não |
| Logitech | Receptor, cabo ou Bluetooth | Ainda não |
| PlayStation: DualShock 4 e DualSense | Cabo ou Bluetooth | Ainda não |
| Xbox e outros controles XInput | Nível aproximado | Ainda não |
| Razer | Com o Synapse 3 ou 4 aberto | Ainda não |
| HyperX Cloud Stinger 2, Stinger Core e Pulsefire Haste 2 | Receptor USB | Ainda não |
| JBL Quantum 910 | Receptor USB | Ainda não |
| Attack Shark R1, X6, X11 e X11 SE | Receptor USB | Ainda não |
| DELUX M600 Pro e Rapoo MT760 Mini | Receptor USB | Ainda não |

"Sim" é leitura conferida com o aparelho na mão. "Ainda não" é leitura que passa nos testes com dados gravados e espera a confirmação de quem tem um. O HyperX Cloud Stinger original, de PS4, aparece na lista sem o nível da bateria.

**Tem um desses, ou o seu não aparece?** [Conte aqui](https://github.com/TutsGita/Volti/issues/new/choose).

## Como usar

1. [Baixe o Setup](https://github.com/TutsGita/Volti/releases/latest) e instale. Não pede administrador.
2. Ligue seus aparelhos. Eles aparecem sozinhos perto do relógio.
3. Clique no ícone para abrir a lista, e num aparelho para mudar as opções dele.

O ícone não apareceu? Procure na setinha ao lado do relógio e arraste para fora. A janela funciona inteira pelo teclado e com leitor de tela, em português, inglês e chinês.

## Privacidade

Sem conta, sem anúncio e sem telemetria. O nível dos aparelhos fica no seu computador. O Volti só usa a internet para procurar uma versão nova aqui no GitHub, no máximo uma vez por dia, quando você abre a janela. Ele nunca instala sem o seu clique.

## Mais detalhes

<details>
<summary><b>O Windows avisou "editor desconhecido"</b></summary>
<br>

O programa não tem assinatura paga, então o Windows pode mostrar esse aviso na primeira vez. Para conferir o arquivo, compare o SHA-256 dele com o `SHA256SUMS.txt` da [página da versão](https://github.com/TutsGita/Volti/releases/latest).

</details>

<details>
<summary><b>Usar sem instalar</b></summary>
<br>

Baixe o `portable.zip` na [página da versão](https://github.com/TutsGita/Volti/releases/latest), extraia a pasta e abra `Volti.exe`. Precisa de Windows 10 (versão 1607 ou mais nova) ou 11, de 64 bits.

</details>

<details>
<summary><b>Já uso o Volti 1</b></summary>
<br>

Atualize pelo próprio programa ou instale por cima. Nomes, limites e início com o Windows continuam. Saem os três layouts, o gráfico de 24 horas e parte dos temas.

</details>

<details>
<summary><b>Quanto ele pesa</b></summary>
<br>

| Memória | Volti 1.1.2 | Volti 2.0 |
| --- | --- | --- |
| Só perto do relógio | 9 MB | **1,3 MB** |
| Com a janela aberta | 22 MB | **4 MB** |

Medido em janeiro de 2027 num Windows 11, duas vezes cada versão, com um mouse e um headset.

</details>

<details>
<summary><b>Onde ficam os ajustes e o histórico</b></summary>
<br>

Os ajustes ficam em `HKEY_CURRENT_USER\Software\Volti`, e o histórico, em `%LOCALAPPDATA%\Volti`. O desinstalador deixa os dois, para o caso de você voltar. Apague-os se quiser. O histórico inclui o identificador de cada aparelho, então não publique esses arquivos.

</details>

<details>
<summary><b>Compilar</b></summary>
<br>

Precisa do [Rust](https://rustup.rs) para Windows. Nenhuma outra biblioteca além da `windows-sys`.

```powershell
cargo test
cargo build --release
cargo run --features demo -- --devices 5   # aparelhos de exemplo
.\scripts\package.ps1                      # instalador e zips (com o Inno Setup 6)
```

O visual e as regras da interface estão em [DESIGN.md](DESIGN.md).

</details>

## Licença

Software livre sob a [GNU AGPL 3.0](LICENSE) (`AGPL-3.0-only`): quem redistribuir precisa oferecer o código correspondente. Os protocolos e referências de Joule, OpenMouse, Halo Battery, HyperBatteryMonitor, Solaar, Linux `hid-playstation`, Razer Battery Widget e outros estão em [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md). O que mudou em cada versão está no [CHANGELOG.md](CHANGELOG.md).

<sub>As janelas das imagens são desenhadas pelo próprio Volti, com aparelhos de exemplo. As marcas citadas pertencem aos seus donos, e o Volti não tem ligação com elas.</sub>
