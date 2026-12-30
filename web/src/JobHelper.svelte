<script lang="ts">
  import { locale, t } from './i18n'
  let id = $state(''),
    program = $state(''),
    args = $state(''),
    tool = $state('run_task'),
    seconds = $state(30),
    workflowOnly = $state(false),
    copied = $state('')
  let idError = $derived(id.trim() !== '' && !/^[A-Za-z0-9_-]{1,48}$/.test(id.trim()))
  let programError = $derived(program.trim() !== '' && !isAbsolute(program.trim()))
  let secondsError = $derived(!Number.isInteger(seconds) || seconds < 1 || seconds > 120)
  let valid = $derived(
    id.trim() !== '' &&
      !idError &&
      program.trim() !== '' &&
      !programError &&
      !secondsError,
  )
  let snippet = $derived.by(() => {
    if (!valid) return ''
    const values = args
      .split(/\r?\n/)
      .filter((line) => line.trim() !== '')
      .map((line) => JSON.stringify(line))
    return [
      `[${id.trim()}]`,
      `program = ${JSON.stringify(program.trim())}`,
      values.length
        ? `args = [\n${values.map((value) => `  ${value},`).join('\n')}\n]`
        : 'args = []',
      `tool = ${JSON.stringify(tool)}`,
      `seconds = ${seconds}`,
      `workflow_only = ${workflowOnly}`,
    ].join('\n')
  })
  function isAbsolute(value: string) {
    return /^[A-Za-z]:[\\/]/.test(value) || value.startsWith('/') || value.startsWith('\\\\')
  }
  async function copy() {
    if (!snippet) return
    try {
      await navigator.clipboard.writeText(snippet)
      copied = t($locale, 'jh.copied')
    } catch {
      copied = t($locale, 'jh.copyFailed')
    }
  }
</script>

<details class="job-helper">
  <summary>{t($locale, 'jh.summary')}</summary>
  <p class="section-help">{t($locale, 'jh.intro')}</p>
  <div class="fields">
    <label>
      {t($locale, 'jh.id')}<input
        maxlength="48"
        placeholder={t($locale, 'jh.idPlaceholder')}
        bind:value={id}
      />
      {#if idError}<small class="error">{t($locale, 'jh.invalidId')}</small>{/if}
    </label>
    <label>
      {t($locale, 'jh.program')}<input
        placeholder={t($locale, 'jh.programPlaceholder')}
        bind:value={program}
      />
      {#if programError}<small class="error">{t($locale, 'jh.invalidProgram')}</small>{/if}
    </label>
    <label>
      {t($locale, 'jh.tool')}<select bind:value={tool}>
        <option value="run_task">{t($locale, 'jh.toolRun')}</option>
        <option value="browser_snapshot">{t($locale, 'jh.toolBrowser')}</option>
      </select>
    </label>
    <label>
      {t($locale, 'jh.seconds')}<input
        type="number"
        min="1"
        max="120"
        required
        bind:value={seconds}
      />
      {#if secondsError}<small class="error">{t($locale, 'jh.invalidSeconds')}</small>{/if}
    </label>
  </div>
  <label>
    {t($locale, 'jh.args')}<textarea
      rows="3"
      placeholder={t($locale, 'jh.argsPlaceholder')}
      bind:value={args}
    ></textarea>
    <small>{t($locale, 'jh.argsHelp')}</small>
  </label>
  <label class="check-line">
    <input type="checkbox" bind:checked={workflowOnly} />
    <span>{t($locale, 'jh.workflowOnly')}</span>
  </label>
  {#if snippet}
    <small class="preview-label">{t($locale, 'jh.preview')}</small>
    <pre>{snippet}</pre>
    <div class="inline">
      <button type="button" onclick={copy}>{t($locale, 'jh.copy')}</button>
      {#if copied}<small role="status">{copied}</small>{/if}
    </div>
  {/if}
  <p class="section-help">{t($locale, 'jh.note')}</p>
</details>

<style>
  .job-helper {
    margin: 18px 0;
    padding: 16px 18px;
    border: 1px solid var(--line);
    border-radius: 10px;
    background: var(--surface);
  }
  .job-helper summary {
    font-size: 13px;
    font-weight: 600;
  }
  .job-helper .section-help {
    margin: 8px 0 12px;
  }
  .job-helper label {
    margin: 10px 0;
  }
  .job-helper label.check-line {
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .job-helper .error {
    color: var(--danger);
  }
  .preview-label {
    display: block;
    margin-top: 12px;
  }
</style>
