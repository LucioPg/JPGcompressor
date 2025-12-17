# JPEG Compressor

Un'applicazione GUI scritta in Rust per comprimere file JPEG senza perdita di qualità utilizzando mozjpeg.

## Funzionalità

- ✅ **Interfaccia Grafica Intuitiva** - GUI moderna e facile da usare basata su egui
- ✅ **Selezione File Multipla** - Seleziona file individualmente o intere cartelle
- ✅ **Drag & Drop** - Trascina i file direttamente nell'applicazione
- ✅ **Compressione Lossless** - Ottimizzazione JPEG senza perdita di qualità
- ✅ **Elaborazione Batch** - Processa più file contemporaneamente
- ✅ **Feedback in Tempo Reale** - Barra di progresso e statistiche di compressione
- ✅ **Design Semplice** - Interfaccia pulita con icone intuitive

## Requisiti di Sistema

- Rust 1.70 o versione successiva
- Windows, macOS o Linux

## Installazione

### Prerequisiti

Assicurati di avere Rust installato. Se non lo hai, scaricalo da [rustup.rs](https://rustup.rs/):

```bash
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
```

### Clonazione e Compilazione

```bash
# Clona il repository
git clone https://github.com/tu-username/compressor.git
cd compressor

# Compila il progetto
cargo build --release

# Esegui l'applicazione
cargo run --release
```

## Come Usare

### 1. Avvio dell'Applicazione

Esegui il comando:

```bash
cargo run
```

L'applicazione si aprirà con una finestra principale.

### 2. Aggiunta File

Ci sono tre modi per aggiungere file JPEG all'applicazione:

#### Metodo 1: Selezione File
1. Clicca sul pulsante **"📂 Select Files"**
2. Naviga fino ai file JPEG desiderati
3. Seleziona uno o più file
4. Clicca "Apri"

#### Metodo 2: Selezione Cartella
1. Clicca sul pulsante **"📁 Select Folder"**
2. Scegli una cartella contenente file JPEG
3. L'applicazione scansionerà automaticamente tutti i file .jpg e .jpeg nella cartella

#### Metodo 3: Drag & Drop
1. Apri il file manager del tuo sistema
2. Seleziona uno o più file JPEG
3. Trascinali direttamente nell'area grigia dell'applicazione

### 3. Visualizzazione dei File

Una volta aggiunti, i file appariranno nella lista "Files to process:" con:
- 📁 Nome del file
- 📊 Dimensione originale
- ⏳ Icona di stato (in attesa)

### 4. Elaborazione dei File

1. Clicca sul pulsante **"🚀 Process All"** per iniziare la compressione
2. La barra di progresso mostrerà l'avanzamento dell'elaborazione
3. Le icone di stato cambieranno durante il processo:
   - ⏳ In attesa
   - ⚙️ In elaborazione
   - ✅ Completato

### 5. Risultati

Per ogni file elaborato, vedrai:
- ✅ Icona di completamento
- 📊 Dimensione originale → Dimensione compressa
- 📈 Percentuale di riduzione

I file compressi verranno salvati con il suffisso `_compressed` nella stessa posizione dei file originali.

### 6. Pulizia

Per rimuovere tutti i file dalla lista, clicca sul pulsante **"🗑️ Clear All"**.

## Struttura del Progetto

```
compressor/
├── Cargo.toml              # Dipendenze e configurazione
├── README.md              # Questo file
├── src/
│   ├── main.rs            # Entry point dell'applicazione
│   ├── app.rs             # Logica principale dell'applicazione
│   ├── gui/               # Componenti dell'interfaccia grafica
│   │   ├── mod.rs
│   │   └── main_window.rs
│   ├── processing/        # Logica di compressione
│   │   ├── mod.rs
│   │   ├── jpeg_optimizer.rs
│   │   └── batch_processor.rs
│   └── utils/             # Funzioni di utilità
│       ├── mod.rs
│       └── file_dialog.rs
```

## Dipendenze Principali

- `eframe` / `egui` - Framework per l'interfaccia grafica
- `mozjpeg` - Libreria per ottimizzazione JPEG
- `rfd` - Dialoghi di selezione file nativi
- `rayon` - Elaborazione parallela
- `anyhow` - Gestione errori

## Note Tecniche

### Qualità di Compressione

L'applicazione utilizza mozjpeg con impostazioni predefinite:
- Qualità: 95%
- Modalità progressiva abilitata
- Ottimizzazione delle tabelle Huffman
- Rimozione metadata non essenziali

### Gestione della Memoria

- Elaborazione parallela per ottimizzare le performance
- Gestione efficiente di file di grandi dimensioni
- Non carica interamente i file in memoria

### Compatibilità

- Supporta formati `.jpg` e `.jpeg`
- Compatibile con Windows, macOS e Linux
- Nessuna dipendenza esterna richiesta

## Risoluzione dei Problemi

### L'applicazione non si avvia
- Assicurati di avere Rust installato (versione 1.70+)
- Verifica che tutte le dipendenze siano installate con `cargo build`
- Su Windows, assicurati di avere il Microsoft Visual C++ Build Tools

### La compressione non funziona
- Verifica che i file siano in formato JPEG valido
- Controlla i permessi di scrittura nella cartella del file
- Prova con un file di dimensioni ridotte prima

### Performance lente
- Chiudi altre applicazioni che consumano molta CPU/RAM
- Per molti file, considera di elaborarli in lotti più piccoli
- Assicurati di avere spazio sufficiente su disco

## Sviluppo Futuro

### Funzionalità pianificate:
- [ ] Opzioni di qualità configurabili
- [ ] Supporto per altri formati di immagine (PNG, WebP)
- [ ] Anteprime delle immagini nell'interfaccia
- [ ] Selezione della cartella di output
- [ ] Annullamento dell'elaborazione
- [ ] Statistiche dettagliate
- [ ] Temi personalizzabili
- [ ] Supporto per la conservazione dei metadata

### Contributi
I contributi sono benvenuti! Per contribuire:
1. Forka il repository
2. Crea un branch per la tua funzionalità
3. Fai il commit delle tue modifiche
4. Apri una Pull Request

## Licenza

Questo progetto è rilasciato sotto licenza MIT. Vedi il file `LICENSE` per dettagli.

## Ringraziamenti

- A Rust community per gli eccellenti strumenti di sviluppo
- Al team egui per il framework GUI
- A mozjpeg per l'ottimizzazione JPEG
- A tutti i contributor che hanno reso possibile questo progetto