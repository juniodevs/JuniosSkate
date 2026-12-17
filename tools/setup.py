"""First-run setup window and packaged Python conversion worker."""
from pathlib import Path
import argparse,os,queue,runpy,sys,threading,traceback
import hashlib
if not hasattr(hashlib, 'file_digest'):
    def _file_digest(fileobj, digest, /, *, _bufsize=2**18):
        h = hashlib.new(digest) if isinstance(digest, str) else digest()
        while True:
            chunk = fileobj.read(_bufsize)
            if not chunk:
                break
            h.update(chunk)
        return h
    hashlib.file_digest = _file_digest

ROOT=Path(getattr(sys,'_MEIPASS',Path(__file__).resolve().parents[1]))
sys.path.insert(0,str(ROOT))

def saved_source(marker):
    path=marker.get('source')
    if not isinstance(path,str):return None
    selected=Path(path)
    if selected.is_file() or selected.is_dir():return selected
    return None

def main():
    if len(sys.argv)>1 and sys.argv[1]=='--character-import':
        # Keep the importer inside the already versioned setup payload: even
        # protocol-1 updaters deliver it atomically with the game executable.
        importer=ROOT/'tools/mixamo_to_skate'
        sys.path.insert(0,str(importer))
        from main import main as import_character
        return import_character(sys.argv[2:])
    if len(sys.argv)>2 and sys.argv[1]=='--task':
        script=Path(sys.argv[2])
        if not script.is_absolute():script=ROOT/script
        script=script.resolve()
        if not script.is_relative_to((ROOT/'tools').resolve()):raise RuntimeError('Invalid conversion script')
        sys.path.insert(0,str(script.parent))
        sys.argv=[str(script),*sys.argv[3:]]
        runpy.run_path(str(script),run_name='__main__')
        return 0
    parser=argparse.ArgumentParser()
    parser.add_argument('--base',type=Path,required=True)
    parser.add_argument('--game-exe',type=Path,required=True)
    parser.add_argument('--refresh',action='store_true')
    parser.add_argument('--workers',type=int,default=None,help='Número de workers para conversão de mapas')
    args=parser.parse_args()
    import tkinter as tk
    from tkinter import filedialog,messagebox,ttk
    from tools.asset_pipeline.customiser_setup import install
    from tools.asset_pipeline.versions import installed, fingerprints, changed_groups
    from tools.asset_pipeline.group_receipts import damaged
    previous=installed(args.base) if args.refresh else None
    changed=changed_groups(previous[1].get('pipelines',{}),fingerprints()) if previous else set()
    if previous:changed.update(damaged(*previous,exclude=changed))
    updating=previous is not None
    reuse=saved_source(previous[1]) if previous else None

    # Detect CPU cores and build worker presets
    cpu_count = os.cpu_count() or 4
    preset_list = []
    preset_list.append(("1 Worker (Econômico - Leve na CPU e RAM)", 1))
    if cpu_count >= 2:
        preset_list.append(("2 Workers (Moderado)", 2))
    if cpu_count >= 4:
        preset_list.append(("4 Workers (Rápido - Recomendado)", 4))
    if cpu_count >= 6:
        preset_list.append(("6 Workers (Muito Rápido)", 6))
    if cpu_count >= 8:
        preset_list.append(("8 Workers (Alto Desempenho)", 8))
    if not any(count == cpu_count for _, count in preset_list) and cpu_count > 1:
        preset_list.append((f"{cpu_count} Workers (Máximo - Todos os {cpu_count} núcleos)", cpu_count))

    worker_labels = [label for label, _ in preset_list]
    worker_map = {label: count for label, count in preset_list}

    if args.workers:
        default_label = next((l for l, c in preset_list if c == args.workers), None)
        if not default_label:
            default_label = f"{args.workers} Workers (Personalizado)"
            worker_labels.append(default_label)
            worker_map[default_label] = args.workers
    elif cpu_count >= 6:
        default_label = next((l for l, c in preset_list if c == 6), worker_labels[-1])
    elif cpu_count >= 4:
        default_label = next((l for l, c in preset_list if c == 4), worker_labels[-1])
    else:
        default_label = worker_labels[-1]

    window=tk.Tk()
    window.title('Skate 3 PC - Configuração e Extração')
    window.geometry('720x470')
    window.resizable(False,False)
    icon=ROOT/'docs/images/skating-crab.ico'
    if icon.is_file():window.iconbitmap(str(icon))
    frame=ttk.Frame(window,padding=20)
    frame.pack(fill='both',expand=True)

    header_text = 'Atualizar Arquivos do Skate 3' if updating else 'Configuração do Skate 3 PC'
    ttk.Label(frame,text=header_text,font=('Segoe UI',18,'bold')).pack(anchor='w',pady=(0,8))

    desc_text = (
        'Selecione o default.xex na pasta do jogo ou a ISO do Xbox 360.\n'
        'O instalador prepara os modelos, física, customização e todos os mapas.\n'
        'A conversão é feita localmente no seu computador.'
    )
    ttk.Label(frame,text=desc_text,font=('Segoe UI',10),justify='left').pack(anchor='w',pady=(0,10))

    # Worker selector frame
    worker_box = ttk.LabelFrame(frame, text='Desempenho da Extração (Workers)', padding=(12, 8))
    worker_box.pack(fill='x', pady=(0, 12))

    worker_row = ttk.Frame(worker_box)
    worker_row.pack(fill='x')
    ttk.Label(worker_row, text='Velocidade / Núcleos:', font=('Segoe UI', 9, 'bold')).pack(side='left', padx=(0, 8))
    worker_combo = ttk.Combobox(worker_row, values=worker_labels, state='readonly', width=45)
    worker_combo.set(default_label)
    worker_combo.pack(side='left', padx=(0, 10))

    ttk.Label(
        worker_box,
        text=f'Detectados {cpu_count} núcleos na CPU. Mais workers aceleram bastante a conversão dos mapas.',
        font=('Segoe UI', 8),
        foreground='#555555'
    ).pack(anchor='w', pady=(4, 0))

    # Progress box
    progress_box = ttk.LabelFrame(frame, text='Progresso da Instalação', padding=(12, 8))
    progress_box.pack(fill='x', pady=(0, 10))

    top_prog = ttk.Frame(progress_box)
    top_prog.pack(fill='x', pady=(0, 4))

    stage_var = tk.StringVar(value=('Reutilizando fonte anterior…' if reuse else 'Aguardando seleção do jogo.') if updating else 'Aguardando seleção do jogo.')
    ttk.Label(top_prog, textvariable=stage_var, font=('Segoe UI', 9, 'bold')).pack(side='left')

    percent_var = tk.StringVar(value='0%')
    ttk.Label(top_prog, textvariable=percent_var, font=('Segoe UI', 9, 'bold')).pack(side='right')

    progress_val = tk.DoubleVar(value=0.0)
    progress = ttk.Progressbar(progress_box, mode='determinate', maximum=100, variable=progress_val)
    progress.pack(fill='x', pady=(2, 6))

    detail_var = tk.StringVar(value='Clique no botão abaixo para selecionar o jogo e iniciar.' if not (updating and reuse) else 'Reutilizando fonte anterior...')
    ttk.Label(progress_box, textvariable=detail_var, font=('Segoe UI', 8), foreground='#444444', wraplength=660).pack(anchor='w')

    messages=queue.Queue()
    running=False
    success=False

    def begin(iso):
        nonlocal running
        button.config(state='disabled')
        worker_combo.config(state='disabled')
        running=True
        selected_workers = worker_map.get(worker_combo.get(), 4)
        os.environ['SKATE_CONVERSION_WORKERS'] = str(selected_workers)
        os.environ['SKATE_SETUP_MAP_WORKERS'] = str(selected_workers)
        stage_var.set('Iniciando extração...')
        detail_var.set(f'Executando com {selected_workers} workers paralelos...')
        percent_var.set('1%')
        progress_val.set(1.0)

        def work():
            try:
                installed_root=install(
                    Path(iso),
                    args.base,
                    args.game_exe,
                    lambda text:messages.put(('progress',text)),
                    refresh=updating,
                    workers=selected_workers
                )
                from tools.asset_pipeline.optional_content import summary
                warnings=summary(installed_root)
                messages.put(('done',f'Pronto com {len(warnings)} avisos opcionais.' if warnings else 'Ready'))
            except Exception as error:
                args.base.mkdir(parents=True,exist_ok=True)
                (args.base/'setup-error.log').write_text(traceback.format_exc(),encoding='utf-8')
                messages.put(('error',str(error)))
        threading.Thread(target=work,daemon=True).start()

    def start():
        nonlocal running
        if running:return
        iso=filedialog.askopenfilename(
            parent=window,
            title='Selecione o default.xex ou a ISO do Skate 3',
            filetypes=[('Jogo Skate 3','default.xex *.iso'),('Executável Skate 3','default.xex'),('ISO Xbox 360','*.iso')]
        )
        if not iso:return
        begin(iso)

    def close():
        if running:
            messagebox.showinfo('Instalação em andamento','Aguarde o término da conversão atual. Os arquivos originais não são alterados.',parent=window)
        else:window.destroy()

    buttons=ttk.Frame(frame)
    buttons.pack(anchor='e',pady=(6,0))
    button=ttk.Button(buttons,text='Selecionar ISO ou default.xex',command=start)
    button.pack(side='left')

    tracker = {
        'val': 1.0,
        'total_maps': 0,
        'done_maps': 0
    }

    def poll():
        nonlocal running,success
        while not messages.empty():
            kind,text=messages.get_nowait()
            if kind == 'progress':
                text_lower = text.lower()
                detail_var.set(text)

                if 'extracting your iso' in text_lower or 'extract-xiso' in text_lower:
                    tracker['val'] = max(tracker['val'], 6.0)
                    stage_var.set("Extraindo arquivos da imagem ISO...")
                elif 'extracting animation banks' in text_lower:
                    tracker['val'] = max(tracker['val'], 14.0)
                    stage_var.set("Extraindo animações e dados de controle...")
                elif 'converting physics' in text_lower:
                    tracker['val'] = max(tracker['val'], 17.0)
                    stage_var.set("Convertendo física e tabelas VLT...")
                elif 'original scoring' in text_lower or 'hud' in text_lower:
                    tracker['val'] = max(tracker['val'], 20.0)
                    stage_var.set("Processando HUD e interface...")
                elif 'preparing the skater model' in text_lower:
                    tracker['val'] = max(tracker['val'], 23.0)
                    stage_var.set("Extraindo modelo 3D do skatista e texturas...")
                elif 'building the skater' in text_lower:
                    tracker['val'] = max(tracker['val'], 26.0)
                    stage_var.set("Montando modelo e rig do skatista...")
                elif 'validating skater' in text_lower:
                    tracker['val'] = max(tracker['val'], 28.0)
                    stage_var.set("Validando dados base do skatista...")
                elif 'preparing authored movable-object' in text_lower:
                    tracker['val'] = max(tracker['val'], 30.0)
                    stage_var.set("Preparando objetos dinâmicos (DMO)...")
                elif 'converting ' in text_lower and ' maps with ' in text_lower:
                    import re
                    m = re.search(r'converting (\d+) maps with (\d+) workers', text_lower)
                    if m:
                        tracker['total_maps'] = int(m.group(1))
                    tracker['val'] = max(tracker['val'], 32.0)
                    stage_var.set(f"Convertendo mapas ({tracker['done_maps']}/{tracker['total_maps'] or '?'})...")
                elif 'converted ' in text_lower and ' maps:' in text_lower:
                    import re
                    m = re.search(r'converted (\d+)/(\d+) maps:\s*(.+)', text, re.IGNORECASE)
                    if m:
                        done = int(m.group(1))
                        total = int(m.group(2))
                        name = m.group(3).strip()
                        tracker['done_maps'] = done
                        tracker['total_maps'] = total
                        ratio = done / max(1, total)
                        tracker['val'] = max(tracker['val'], 32.0 + ratio * 53.0)
                        stage_var.set(f"Convertendo mapas ({done}/{total}): {name}")
                elif ': extract ' in text_lower or ': prepare ' in text_lower or ': collision_archive' in text_lower or ': write_map' in text_lower:
                    map_name = text.split(':')[0].strip()
                    stage_var.set(f"Processando mapa: {map_name}")
                    if tracker['total_maps'] > 0:
                        tracker['val'] = min(84.0, tracker['val'] + 0.2)
                elif 'character customiser clothing' in text_lower:
                    tracker['val'] = max(tracker['val'], 86.0)
                    stage_var.set("Processando roupas e partes customizáveis...")
                elif 'authored clothing lighting' in text_lower:
                    tracker['val'] = max(tracker['val'], 90.0)
                    stage_var.set("Calculando iluminação das roupas...")
                elif 'owned pro and special character' in text_lower:
                    tracker['val'] = max(tracker['val'], 94.0)
                    stage_var.set("Convertendo skatistas profissionais...")
                elif 'validating installed runtime inputs' in text_lower:
                    tracker['val'] = max(tracker['val'], 97.0)
                    stage_var.set("Validando arquivos instalados...")
                elif 'game assets are current' in text_lower:
                    tracker['val'] = 100.0
                    stage_var.set("Arquivos já estão atualizados!")
                else:
                    if tracker['val'] < 96.0:
                        tracker['val'] = min(96.0, tracker['val'] + 0.05)

                progress_val.set(tracker['val'])
                percent_var.set(f"{int(tracker['val'])}%")

            elif kind == 'done':
                tracker['val'] = 100.0
                progress_val.set(100.0)
                percent_var.set("100%")
                stage_var.set("Instalação concluída com sucesso!")
                detail_var.set("Todos os arquivos foram extraídos e validados.")
                if text != 'Ready':
                    messagebox.showwarning('Aviso', text, parent=window)
                running=False
                success=True
                window.after(1200, window.destroy)
                return

            elif kind == 'error':
                running=False
                button.config(state='normal')
                worker_combo.config(state='readonly')
                stage_var.set("Erro durante a instalação.")
                detail_var.set(f"Falha: {text}")
                messagebox.showerror('Erro no Setup', text + '\n\nDetalhes salvos em: ' + str(args.base / 'setup-error.log'), parent=window)

        window.after(100,poll)

    window.protocol('WM_DELETE_WINDOW',close)
    window.after(100,poll)
    if updating and reuse is not None:
        window.after(200,lambda:begin(reuse) if not running else None)
    window.mainloop()
    return 0 if success else 2

if __name__=='__main__':raise SystemExit(main())
