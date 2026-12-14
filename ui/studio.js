// Inlined in Settings by settings_host. No listeners or layout work until first use.
(() => {
  const launch = document.getElementById('studioLaunch');
  const pocket = document.getElementById('studioPocket');
  if (EDITOR) return;
  let active;
  launch.onclick = () => open(false);
  pocket.onclick = () => open(true);
  function open(showPocket) {
    if (active) return;
    const dialog = document.createElement('dialog');
    active = dialog;
    dialog.id = 'ydStudio';
    dialog.setAttribute('aria-labelledby','ysHeading');
    // Only catalog constants go into the template. All document data goes through textContent.
    dialog.innerHTML = `<style>
      #ydStudio { width:min(1050px,96vw); max-width:none; max-height:94vh; padding:0; border:1px solid var(--line); color:var(--text); background:var(--sheet); border-radius:22px; box-shadow:0 26px 70px #0005; overflow:auto; }
      #ydStudio::backdrop {background:#090e266b}
      #ydStudio [hidden] { display:none!important }
      #ydStudio :is(header,footer,.ysRow) {display:flex; align-items:center; flex-wrap:wrap; gap:8px}
      #ydStudio :is(header,footer) {padding:14px 18px; background:var(--card); position:sticky; z-index:2}
      #ydStudio header {top:0; border-bottom:1px solid var(--line)}
      #ydStudio footer {bottom:0; border-top:1px solid var(--line)}
      #ydStudio :is(button,input,select) {max-width:100%; min-width:0; border-radius:9px; font-size:13px}
      #ydStudio :is(button,select) {min-height:32px; padding-inline:12px}
      #ydStudio select {padding-right:28px;width:auto}
      #ydStudio label {display:flex; align-items:center; gap:6px; color:var(--text2);font-size:13px}
      #ydStudio input[type=checkbox] {appearance:auto;width:16px;height:16px;accent-color:var(--accent)}
      #ydStudio input[type=number] {width:68px; padding:6px; border:1px solid var(--line); background:var(--control);color:inherit}
      #ydStudio .ysFlex {flex:1;min-width:100px}
      #ysHeading {font-size:19px;line-height:1.25;letter-spacing:-.5px}
      #ydStudio .ysContent {padding:16px 18px;display:grid;gap:12px}
      #ydStudio .ysHint {font-size:12px;line-height:1.5;color:var(--text2)}
      #ydStudio .ysTools {display:grid;gap:12px;background:var(--card);border:1px solid var(--line);border-radius:15px;padding:12px}
      #ysMap {width:100%;position:relative; margin:auto; border-radius:12px; background:radial-gradient(90% 130% at 100% 0,#72d8cb99,transparent 65%),radial-gradient(80% 120% at 20% 100%,#b2a0fa99,transparent 70%),linear-gradient(130deg,#243976,#385a95);box-shadow:inset 0 0 0 1px #fff2; isolation:isolate}
      #ysMap::before {content:''; position:absolute;inset:0; background:radial-gradient(circle,#fff3 1px,transparent 1.5px) 0 0 / 16px 16px}
      #ysMap .ysTile {position:absolute; padding:4px; min-height:0;min-width:0;display:block;text-align:start;background:#12254e9c;border:1px solid #fff7; color:white;overflow:hidden;text-overflow:ellipsis;white-space:nowrap;cursor:grab;touch-action:none;transition:none;box-shadow:0 2px 6px #00162c22}
      #ysMap .ysTile[aria-pressed=true] {outline:2px solid white;outline-offset:1px;z-index:1;background:#135fa5bf}
      #ysMap .ysTile.fixed {cursor:default;background:repeating-linear-gradient(130deg,#21304ab3 0 6px,#344666b3 6px 12px)}
      #ysMap .ysTile.conflict {background:#981c41ce;outline-color:#ffbec6}
      #ysMap .ysTile b {display:block;overflow:hidden;text-overflow:ellipsis}
      #ysMap .ysTile small {font-variant-numeric:tabular-nums;color:#eff4ff}
      #ysPin {max-width:45%}
      #ysTransfer canvas {display:block;max-width:100%;width:min(440px,75vw);margin:auto;image-rendering:pixelated}
      #ysTransfer textarea {width:100%;height:52px;resize:vertical;color:var(--text);background:var(--control);border:1px solid var(--line);border-radius:10px;padding:8px}
      #ysMessage {font-size:13px;color:var(--text2)}
      #ysMessage.bad {color:var(--error)}
      @media(max-height:570px) {#ydStudio :is(header,footer){position:static}}
    </style>
    <header><strong id="ysHeading" class="ysFlex">${t("布局工作室")}</strong>
      <button id="ysReload">${t("重新读取桌面")}</button><button id="ysPhone">YuuDesk Pocket</button>
      <button id="ysClose" aria-label="${t("关闭")}">✕</button></header>
    <div class="ysContent" hidden>
      <section class="ysTools" id="ysTransfer" hidden>
        <strong>YuuDesk Pocket</strong>
        <div class="ysHint">${t("扫码在手机上编辑，或交换 JSON 文件。二维码含栅栏名称、数量和位置，请勿公开分享。不会传输文件内容。")}</div>
        <div class="ysRow"><button id="ysQR">${t("显示二维码")}</button><button id="ysExport">${t("导出布局")}</button><button id="ysImport">${t("导入预览")}</button></div>
        <canvas hidden></canvas>
        <label><textarea id="ysCode" placeholder="${t("粘贴手机返回的 YD1: 代码")}" maxlength="2097156"></textarea><button id="ysPaste">${t("读取代码")}</button></label>
      </section>
      <div class="ysRow"><select id="ysScreen" aria-label="${t("显示器")}"></select>
        <select id="ysPreset" aria-label="${t("布局预设")}"><option value="balanced">${t("均衡布局")}</option><option value="compact">${t("紧凑布局")}</option><option value="left">${t("靠左排列")}</option><option value="right">${t("靠右排列")}</option><option value="grid">${t("整齐网格")}</option></select>
        <label>${t("间距")} <input id="ysGap" type="number" min="0" max="64" value="8"></label>
        <label><input id="ysFit" type="checkbox">${t("调整尺寸")}</label><label><input id="ysWidgets" type="checkbox" checked>${t("归拢小工具")}</label>
        <label><input id="ysAll" type="checkbox">${t("所有显示器")}</label>
        <button id="ysPlan" class="accent">${t("生成预览")}</button>
      </div>
      <div class="ysRow"><span id="ysStats" class="ysFlex ysHint"></span><button id="ysCompare">${t("查看原布局")}</button><button id="ysUndo">${t("撤销")}</button><button id="ysReset">${t("重置预览")}</button></div>
      <div id="ysMap"></div>
      <section class="ysTools"><div class="ysRow"><select id="ysPin" class="ysFlex" aria-label="${t("栅栏名称")}"></select>
        ${['x','y','width','height'].map((k,i)=>`<label>${['X','Y','W','H'][i]}<input type="number" data-edge="${k}"></label>`).join('')}
        <label><input type="checkbox" id="ysLock">${t("保留原位置")}</label></div>
        <div class="ysHint">${t("拖动或使用方向键微调。生成预览会从原布局重新排列选定屏幕。锁定、自动高度及私密栅栏保留原位。应用前自动保存快照。")}</div>
      </section>
    </div>
    <footer><span id="ysMessage" role="status" class="ysFlex"></span><button id="ysApply" class="accent" disabled>${t("应用布局")}</button></footer>`;
    document.body.append(dialog);
    const get = name => dialog.querySelector('#ys' + name);
    const map = get('Map'), list = get('Pin'), screens = get('Screen'), panel = get('Transfer');
    const qr = panel.querySelector('canvas');
    const fields = [...dialog.querySelectorAll('[data-edge]')];
    const history = [], pins = new Set();
    let base, plan, original = false, busy = false, pending;
    const current = () => (original ? base : plan).screens[screens.selectedIndex];
    const selected = () => current()?.fences[list.selectedIndex];
    const fixed = tile => tile.locked || pins.has(tile.id) || original;
    const diff = (a,b) => a.x!==b.x || a.y!==b.y || a.width!==b.width || a.height!==b.height;
    function message(text, error=false) {
      get('Message').textContent = text;
      get('Message').classList.toggle('bad',error);
    }
    function request(op, data={}) {
      if (busy) return;
      busy = true;
      pending = {op,...data};
      dialog.querySelector('.ysContent').inert = true;
      get('Apply').disabled = true;
      send({type:'studio',op,...data});
    }
    function remember() {
      if (history.length >= 20) history.shift();
      history.push({plan:structuredClone(plan), pins:[...pins]});
      qr.hidden = true;
    }
    function update() {
      const screen = current(), tile = selected();
      let changed = 0, blocked = false;
      const conflicts = new Set();
      for (const [n,s] of plan.screens.entries()) {
        s.fences.forEach((a,i) => {
          const moved = diff(a,base.screens[n].fences[i]);
          if (moved) changed++;
          if (!moved) return;
          for (const b of s.fences) {
            if (a!==b && a.x < b.x+b.width && b.x < a.x+a.width && a.y < b.y+b.height && b.y < a.y+a.height) {
              conflicts.add(a.id); conflicts.add(b.id); blocked=true;
            }
          }
        });
      }
      [...map.children].forEach((el,i) => {
        const a = screen.fences[i];
        const x = v => (100*v/screen.width)+'%', y = v => (100*v/screen.height)+'%';
        Object.assign(el.style,{left:x(a.x), top:y(a.y), width:x(a.width), height:y(a.height)});
        el.classList.toggle('fixed',fixed(a));
        el.classList.toggle('conflict',!original && conflicts.has(a.id));
        el.setAttribute('aria-pressed',String(a===tile));
        el.lastChild.textContent = `${a.count} · ${a.width} × ${a.height}`;
      });
      get('Stats').textContent = screen ? `${screen.width} × ${screen.height} DIP   ·   ${tf("{0} 个栅栏",screen.fences.length)}` : '';
      get('Lock').checked = !!tile && (tile.locked || pins.has(tile.id));
      get('Lock').disabled = !tile || tile.locked || original;
      for (const el of fields) {
        el.value = tile?.[el.dataset.edge] ?? '';
        el.disabled = !tile || fixed(tile);
      }
      get('Apply').disabled = busy || !changed || blocked || original;
      get('Undo').disabled = !history.length || original;
      get('Reset').disabled = !changed && !pins.size;
      get('Plan').disabled = !screen || original;
      get('Compare').textContent = original ? t("返回预览") : t("查看原布局");
      get('QR').disabled = get('Export').disabled = original || blocked;
      if (blocked) message(t("存在重叠，请移动红色栅栏或重新生成预览。"),true);
      else if (!screen?.fences.length && !changed) message(t("此屏幕没有可显示的栅栏。请先创建栅栏。"));
      else message(tf("将调整 {0} 个栅栏",changed));
    }
    function render() {
      const s = current(), chosen = list.value;
      map.replaceChildren(); list.replaceChildren();
      map.hidden = !s?.fences.length;
      if (s) {
        map.style.aspectRatio = `${s.width}/${s.height}`;
        map.style.maxWidth = `${Math.min(130,46*s.width/s.height)}vh`;
        for (const [i,tile] of s.fences.entries()) {
          const name = tile.title || `#${i+1}`;
          list.add(new Option(name,tile.id));
          const el = document.createElement('button');
          el.className = 'ysTile'; el.title = name;
          const label = document.createElement('b'); label.textContent = name;
          el.append(label,document.createElement('small')); map.append(el);
          el.onfocus = el.onclick = () => { list.selectedIndex = i; update(); };
          el.onpointerdown = e => {
            if (e.button !== 0) return;
            list.selectedIndex = i; update();
            if (fixed(tile)) return;
            const area = map.getBoundingClientRect(), x=tile.x, y=tile.y;
            el.setPointerCapture(e.pointerId);
            let moved=false;
            el.onpointermove = p => {
              if (!moved) { remember(); moved=true; }
              tile.x = Math.max(0,Math.min(s.width-tile.width,x+Math.round((p.clientX-e.clientX)*s.width/area.width)));
              tile.y = Math.max(0,Math.min(s.height-tile.height,y+Math.round((p.clientY-e.clientY)*s.height/area.height)));
              update();
            };
            el.onlostpointercapture = () => { el.onpointermove = null; };
          };
          el.onkeydown = e => {
            const dir = {ArrowLeft:['x',-1],ArrowRight:['x',1],ArrowUp:['y',-1],ArrowDown:['y',1]}[e.key];
            if (!dir || fixed(tile)) return;
            e.preventDefault();
            edit(dir[0],tile[dir[0]]+dir[1]*(e.shiftKey?10:1));
          };
        }
      }
      if (chosen && [...list.options].some(o=>o.value===chosen)) list.value = chosen;
      update();
    }
    function edit(edge,value) {
      const s = current(), a = selected();
      if (!a || fixed(a) || !Number.isFinite(value)) return update();
      const limits = {x:[0,s.width-a.width], y:[0,s.height-a.height],width:[64,Math.min(8192,s.width-a.x)],height:[36,Math.min(8192,s.height-a.y)]};
      const [lo,hi] = limits[edge];
      remember(); a[edge] = Math.max(lo,Math.min(hi,Math.round(value))); update();
    }
    function receive(event) {
      if (event.data?.type !== 'studio') return;
      busy=false;
      dialog.querySelector('.ysContent').inert=false;
      const result = event.data.result;
      if (result.base) {
        const index = screens.selectedIndex;
        if (!result.plan || base?.revision!==result.base.revision) {
          history.length=0; pins.clear();
        } else remember();
        if (pending.op === 'preview' && pending.screen && result.plan) {
          result.plan.screens = result.plan.screens.map((s,i)=>s.id===pending.screen?s:plan.screens[i]);
        }
        if (pending.op === 'import' || pending.op === 'paste') pins.clear();
        base = result.base; plan = result.plan || structuredClone(base); original=false;
        if (result.gap!=null) get('Gap').value=result.gap;
        screens.replaceChildren(...base.screens.map((s,i)=>new Option(`${t("显示器")} ${i+1}`,s.id)));
        if (index>=0 && index<screens.length) screens.selectedIndex=index;
        dialog.querySelector('.ysContent').hidden=false;
        qr.hidden=true;
        render();
        if (result.applied!=null) message(tf("已应用布局，共调整 {0} 个栅栏。",result.applied));
      } else if (base) update();
      if (result.qr) {
        const rows = result.qr, unit = Math.max(3,Math.floor(480/(rows.length+8)));
        qr.hidden=false; qr.width=qr.height=(rows.length+8)*unit;
        const ctx=qr.getContext('2d'); ctx.fillStyle='#fff';ctx.fillRect(0,0,qr.width,qr.height);ctx.fillStyle='#000';
        rows.forEach((row,y)=>[...row].forEach((bit,x)=>{if (bit==='1')ctx.fillRect((x+4)*unit,(y+4)*unit,unit,unit);}));
      }
      if (result.exported) message(t("布局已导出"));
      if (result.error) message(({
        stale:t("桌面已改变。请重新读取桌面，再次导出。"), full:t("请删除一个旧快照后重试。"),
        overlap:t("存在重叠，请移动红色栅栏或重新生成预览。"), large:t("布局太大，请使用 JSON 文件。"),
        io:t("无法读取或保存，请检查文件权限。")
      })[result.error] || t("布局无效，请检查来源、尺寸和锁定位置。"),true);
    }
    fields.forEach(el=>{el.onchange=()=>edit(el.dataset.edge,el.valueAsNumber);});
    get('Lock').onchange = e => {
      const a = selected(); remember();
      if (e.target.checked) { pins.add(a.id); Object.assign(a,base.screens[screens.selectedIndex].fences[list.selectedIndex]); }
      else pins.delete(a.id);
      update();
    };
    screens.onchange=render; list.onchange=update;
    get('Compare').onclick=()=>{original=!original;render();};
    get('Undo').onclick=()=>{
      const last=history.pop(); if(!last)return;
      pins.clear();last.pins.forEach(id=>pins.add(id));plan=last.plan;qr.hidden=true;render();
    };
    get('Reset').onclick=()=>{remember();pins.clear();original=false;plan=structuredClone(base);render();};
    get('Plan').onclick=()=>{
      const gap=Math.min(64,Math.max(0,Math.round(Number(get('Gap').value)||0)));get('Gap').value=gap;
      request('preview',{revision:base.revision,preset:get('Preset').value,gap,screen:get('All').checked?null:screens.value,
        fit:get('Fit').checked,widgets:get('Widgets').checked,pins:[...pins]});
    };
    get('Apply').onclick=()=>request('apply',{plan});
    get('Reload').onclick=()=>request('load');
    get('Phone').onclick=()=>{panel.hidden=!panel.hidden;qr.hidden=true;dialog.scrollTop=0;};
    get('QR').onclick=()=>{if (qr.hidden) request('qr',{plan});else qr.hidden=true;};
    get('Export').onclick=()=>request('export',{plan});
    get('Import').onclick=()=>request('import');
    get('Paste').onclick=()=>{request('paste',{code:get('Code').value});get('Code').value='';};
    get('Close').onclick=()=>dialog.close();
    dialog.onkeydown=e=>e.stopPropagation();
    dialog.onclose=()=>{wv?.removeEventListener?.('message',receive);dialog.remove();active=null;};
    wv?.addEventListener('message',receive);
    panel.hidden=!showPocket;
    dialog.showModal(); request('load');
  }
})();
