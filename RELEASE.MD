# Guida al Rilascio — `web_checker` su Google Cloud Run

Questa guida descrive passo passo come pubblicare `web_checker` su **Google Cloud Run** con deploy continuo automatico da GitHub (o GitLab/Bitbucket), sfruttando il Free Tier permanente di GCP.

---

## 1. Prerequisiti

- Un account **Google Cloud Platform (GCP)** con un account di fatturazione attivo (necessario anche per il Free Tier).
- Il codice caricato su un repository **GitHub** (o GitLab/Bitbucket).
- *(Opzionale)* [`gcloud` CLI](https://cloud.google.com/sdk/docs/install) installata in locale se preferisci eseguire i comandi da terminale.
- *(Opzionale)* **Docker** installato in locale se vuoi testare l'immagine prima del push.

---

## 2. Verifica pre-rilascio in locale

Prima di fare il push sul branch di rilascio (es. `main`), verifica che formattazione, test, lint e build `release` siano puliti:

```bash
cargo fmt --check
cargo test --offline
cargo clippy --all-targets --offline -- -D warnings
cargo build --release --offline
```

### Verifica rapida del server in locale

```bash
PORT=8080 cargo run --release --offline
```

Apri o verifica i seguenti endpoint:
- Home: `http://127.0.0.1:8080/`
- Link Desk: `http://127.0.0.1:8080/checker`
- Prezzi Carburanti: `http://127.0.0.1:8080/fuel`
- Health check: `http://127.0.0.1:8080/health` (deve restituire `{"status":"ok"}`)

### *(Opzionale)* Test locale del container Docker

```bash
docker build -t web_checker:local .
docker run --rm -p 8080:8080 -e PORT=8080 web_checker:local
```

Verifica che l'immagine finale sia leggera (`docker images web_checker:local`) e risponda correttamente su `http://127.0.0.1:8080/health`.

---

## 3. Push del codice sul repository

Assicurati che `Dockerfile`, `.dockerignore`, `Cargo.toml`, `Cargo.lock` e tutta la cartella `src/` siano inclusi nel commit:

```bash
git status
git add .
git commit -m "Prepare web_checker for Google Cloud Run deployment"
git push origin main
```

---

## 4. Preparazione del progetto Google Cloud (una tantum)

### Da Console Web GCP

1. Apri la [Google Cloud Console](https://console.cloud.google.com/).
2. Crea un nuovo progetto (es. `web-checker-prod`) o seleziona un progetto esistente collegato a un account di fatturazione.
3. Vai su **API e servizi → Libreria** e abilita le seguenti API:
   - **Cloud Run Admin API** (`run.googleapis.com`)
   - **Cloud Build API** (`cloudbuild.googleapis.com`)
   - **Artifact Registry API** (`artifactregistry.googleapis.com`)

### In alternativa, da terminale (`gcloud CLI`)

```bash
gcloud auth login
gcloud config set project <TUO_PROJECT_ID>
gcloud services enable \
  run.googleapis.com \
  cloudbuild.googleapis.com \
  artifactregistry.googleapis.com
```

---

## 5. Configurazione della pipeline di deploy continuo su Cloud Run

1. Nella Google Cloud Console vai su **Cloud Run** e clicca su **Create Service** (*Crea servizio*).
2. Seleziona **Continuously deploy from a repository (Source or Function)** (*Esegui il deployment continuo da un repository*) e clicca su **Set up with Cloud Build**.
3. Collega il tuo account **GitHub** (o GitLab/Bitbucket) e seleziona il repository `web_checker`.
4. Imposta il trigger di build:
   - **Branch**: `^main$` (o il tuo branch principale)
   - **Build Type**: **Dockerfile**
   - **Source location**: `/Dockerfile`
   - Clicca su **Save**.
5. Configura i parametri del servizio Cloud Run:
   - **Service name**: `web-checker`
   - **Region**: `europe-west8` (Milano) oppure `europe-west1` (Belgio)
   - **Authentication**: seleziona **Allow public access** (*Consenti chiamate non autenticate*)
   - **CPU allocation**: **CPU is only allocated during request processing** (default, richiesto per minimizzare i costi)
   - **Autoscaling**:
     - **Minimum number of instances**: `0` (scale-to-zero per rimanere nel Free Tier)
     - **Maximum number of instances**: es. `2` o `3` (protezione contro picchi imprevisti)
6. Espandi **Container(s), Volumes, Networking, Security → Container**:
   - **Container port**: `8080`
   - **Memory**: `256 MiB` o `512 MiB` (più che sufficiente per il binario Rust)
   - **CPU**: `1`
   - *(Opzionale ma consigliato)* **Health checks → Startup probe / Liveness probe**: HTTP GET su `/health` sulla porta `8080`.
7. Clicca su **Create**.

Cloud Build avvierà automaticamente il primo build dal `Dockerfile` (circa 2–5 minuti per la prima compilazione Rust) e al termine Cloud Run pubblicherà il servizio su un URL HTTPS del tipo:

```text
https://web-checker-xxxxxxxxxx-oc.a.run.app
```

---

## 6. Alternativa: deploy manuale da terminale

Se preferisci effettuare un rilascio manuale senza trigger GitHub:

```bash
gcloud run deploy web-checker \
  --source . \
  --region europe-west8 \
  --allow-unauthenticated \
  --port 8080 \
  --min-instances 0 \
  --max-instances 3 \
  --memory 256Mi
```

---

## 7. Verifica post-rilascio

Una volta completato il deploy, controlla l'URL pubblico assegnato da Cloud Run:

```bash
curl -sS https://<URL_SERVIZIO>/health
# Output atteso: {"status":"ok"}
```

Verifica poi da browser:
1. `https://<URL_SERVIZIO>/` — Home page con i pulsanti verso `/checker` e `/fuel` e menu `<app-nav>` coerente.
2. `https://<URL_SERVIZIO>/checker` — Controllo raggiungibilità su un sito pubblico (es. `example.com`).
3. `https://<URL_SERVIZIO>/fuel` — Ricerca prezzi carburanti per una città italiana (es. `Roma` o `Milano`).

In caso di problemi, controlla i log dalla scheda **Logs** del servizio Cloud Run oppure via CLI:

```bash
gcloud run services logs read web-checker --region europe-west8 --limit 50
```

---

## 8. Rilasci successivi e rollback

- **Nuovo rilascio**: con il trigger Cloud Build attivo, ogni `git push origin main` avvia automaticamente la compilazione del nuovo container e il rollout senza downtime.
- **Rollback**: in **Cloud Run → `web-checker` → Revisions**, seleziona la revisione precedente funzionante e clicca su **Manage Traffic** per spostare il `100%` del traffico su quella revisione (ripristino immediato in pochi secondi).

---

## 9. Gestione costi e manutenzione

- **Scale-to-zero**: mantieni `min-instances = 0` per evitare costi di idle; la prima richiesta dopo ~15 minuti di inattività avrà un breve cold start (~300–800 ms).
- **Pulizia Artifact Registry**: ogni deploy genera una nuova immagine (~20 MB). Per restare entro i **0,5 GB gratuiti** di Artifact Registry, configura una **Cleanup policy** sul repository `cloud-run-source-deploy` in **Artifact Registry** (es. mantieni solo le ultime 5–10 immagini).
- **Budget Alert**: imposta un avviso di budget in **Fatturazione → Budget e avvisi** (es. soglia a `1 €` o `5 €`) per monitorare eventuali consumi imprevisti.
