import { writable } from 'svelte/store'

export type Locale = 'en' | 'id'

export const LOCALES: { id: Locale; label: string }[] = [
  { id: 'en', label: 'English' },
  { id: 'id', label: 'Bahasa Indonesia' },
]

function initialLocale(): Locale {
  if (typeof localStorage !== 'undefined') {
    const stored = localStorage.getItem('locale')
    if (stored === 'en' || stored === 'id') return stored
  }
  if (typeof navigator !== 'undefined' && navigator.language.toLowerCase().startsWith('id')) {
    return 'id'
  }
  return 'en'
}

export const locale = writable<Locale>(initialLocale())

export function setLocale(next: Locale) {
  locale.set(next)
  if (typeof localStorage !== 'undefined') localStorage.setItem('locale', next)
}

const en = {
  'nav.overview': 'Overview',
  'nav.connections': 'Connections',
  'nav.approvals': 'Approvals',
  'nav.policies': 'Policies',
  'nav.memory': 'Memory',
  'nav.models': 'Models',
  'nav.chat': 'Chat',
  'nav.workflows': 'Workflows',
  'nav.activity': 'Activity',
  'nav.settings': 'Settings',
  'nav.help': 'Help & guide',
  'group.gateway': 'Gateway',
  'group.workspace': 'Workspace',
  'group.automation': 'Automate',
  'status.offline': 'Offline',
  'status.emergencyLock': 'Emergency lock',
  'status.paused': 'Access paused',
  'status.running': 'Gateway running · local only',
  'status.synced': 'Synced just now',
  'status.connecting': 'Connecting',
  'action.refresh': 'Refresh',
  'action.toggleTheme': 'Toggle theme',
  'action.signOut': 'Sign out',
  'action.killSwitch': 'Kill switch',
  'action.dismiss': 'Dismiss',
  'action.resume': 'Resume',
  'action.pauseAccess': 'Pause access',
  'action.addConnection': 'Add connection',
  'action.reject': 'Reject',
  'action.revoke': 'Revoke',
  'action.approveOnce': 'Approve once',
  'action.reviewRequest': 'Review request',
  'action.savePolicy': 'Save policy',
  'action.discardEdits': 'Discard edits',
  'action.cancel': 'Cancel',
  'action.done': 'Done',
  'action.createToken': 'Create token',
  'action.testConnection': 'Test connection',
  'action.testingConnection': 'Testing connection...',
  'page.overview': 'Overview',
  'page.connections': 'Connections',
  'page.approvals': 'Approvals',
  'page.policies': 'Policies',
  'page.memory': 'Memory',
  'page.models': 'Models',
  'page.chat': 'Chat',
  'page.workflows': 'Workflows',
  'page.activity': 'Activity',
  'page.settings': 'Settings',
  'page.connectionsDesc':
    'Each connection is one AI client with its own token. Add a connection, copy its address and token into the client, and revoke it when done.',
  'page.approvalsDesc':
    'Requests that need your decision. Check the evidence, then approve once or reject.',
  'page.policiesDesc':
    'Defaults for new connections, tool permissions, and concurrent access. Existing token lifetimes stay unchanged.',
  'page.settingsDesc':
    'Desktop app, appearance, connectors and virtual desktop. The gateway itself stays owned by the CLI and this host.',
  'page.memoryDesc':
    'Notes and handoffs shared between sessions and agents. Never store secrets; agents only see entries when their token and tool rule allow it.',
  'page.modelsDesc':
    'Choose models for chat and semantic memory, or open the model guide to compare device requirements. Credentials and model servers stay on this host.',
  'page.chatDesc':
    'Ask the local model about this workspace. Suggested tools run through your agent token and its policy.',
  'page.workflowsDesc':
    'Run registered jobs in sequence. Each step requires Allow. A failed step stops the run and its schedule.',
  'page.activityDesc':
    'Up to 100 recent tool runs and events. Export contains no arguments or results.',
  'overview.noRequests': 'No requests need your decision.',
  'overview.requestNeeds': '{count} request needs your decision.',
  'overview.requestsNeed': '{count} requests need your decision.',
  'overview.connectionActive': '{count} connection is active.',
  'overview.connectionsActive': '{count} connections are active.',
  'locked.title': 'Gateway locked',
  'locked.body':
    'Agent tokens are revoked. Open requests have expired. Review activity before unlocking. Access stays paused until you resume it.',
  'locked.confirm': 'Remove the emergency lock? Tokens and schedules stay disabled.',
  'locked.unlocked': 'Unlocked. Access remains paused.',
  'locked.unlock': 'Unlock gateway',
  'notice.paused': 'New tool calls are paused. Resume access from Overview.',
  'tabs.approvalView': 'Approval view',
  'tabs.queue': 'Queue · {count}',
  'tabs.channels': 'Channels',
  'tabs.policiesView': 'Policies view',
  'tabs.rules': 'Rules',
  'tabs.concurrency': 'Concurrency',
  'start.title': 'Start here',
  'start.intro':
    'Three steps to connect your first AI assistant. Every change still waits for your approval when a rule says Ask.',
  'start.step1Title': 'Create a connection.',
  'start.step1':
    'Give this AI client its own token. Read only and a timed lease are the safest first settings.',
  'start.step2Title': 'Paste the address and token into your AI client.',
  'start.step2':
    "The address is below. Paste the token into the client's MCP settings as a Bearer token, never into a chat message.",
  'start.step3Title': 'Review requests when they arrive.',
  'start.step3':
    'Anything set to Ask waits under Approvals. Approve once or reject; a request expires if you do nothing.',
  'start.addFirst': 'Add your first connection',
  'start.openGuide': 'Open the guide',
  'ov.decisionQueue': 'Decision queue',
  'ov.pending': '{count} pending',
  'ov.allApprovals': 'All approvals',
  'ov.recentlyResolved': 'Recently resolved',
  'ov.activity': 'Activity',
  'ov.allActivity': 'All activity',
  'ov.noRuns': 'No recorded runs yet',
  'ov.noRunsSub': 'Tool calls appear here after they resolve.',
  'ov.inProgress': 'In progress',
  'ov.addressTitle': 'Address for AI clients',
  'ov.tagLocal': 'Local',
  'ov.addressHelp':
    "Paste this MCP address into your AI client and send that connection's token as a Bearer token. It stays on this computer unless you connect a tunnel. The owner key is only for this console.",
  'ov.gateway': 'Gateway',
  'ov.status': 'Status',
  'ov.running': 'Running',
  'ov.workspace': 'Workspace',
  'ov.ownerApi': 'Owner API',
  'ov.mcpListener': 'MCP listener',
  'ov.version': 'Version',
  'ov.posture': 'Access posture',
  'ov.connections': 'Connections',
  'ov.activeCount': '{count} active',
  'ov.inFlight': 'Calls in flight',
  'ov.of': '{a} of {b}',
  'ov.newTokens': 'New tokens',
  'ov.readOnly': 'Read only',
  'ov.followRules': 'Follow tool rules',
  'ov.approvalWindow': 'Approval window',
  'ov.minutes': '{count} min',
  'ov.minutesLeft': '{count} min left',
  'ov.expires': 'Expires {time}',
  'ov.killNote':
    'Kill switch revokes every token, clears pending requests and stops running jobs.',
  'ov.emptyApprovals': 'Nothing to review',
  'ov.emptyApprovalsSub': 'Requests that need your approval will appear here.',
  'settings.desktopApp': 'Desktop app',
  'settings.appearance': 'Appearance',
  'settings.theme': 'Theme',
  'settings.themeLight': 'Light',
  'settings.themeDark': 'Dark',
  'settings.themeSystem': 'System',
  'settings.themeHelp': 'Follow the host setting by default.',
  'settings.language': 'Language',
  'settings.languageHelp': 'Choose the language for the console. Changes apply immediately.',
  'conn.gatewayEndpoint': 'Gateway endpoint',
  'conn.copyEndpoint': 'Copy endpoint',
  'conn.helper':
    'Loopback only. Remote clients use an HTTPS tunnel you operate; only the MCP listener is forwarded, never the owner API.',
  'conn.active': 'Active connections',
  'conn.tokens': '{count} tokens',
  'conn.noActive': 'No active tokens. Add a connection to grant an agent access.',
  'conn.pageNote':
    'Read-only tokens cannot write or start jobs. Tool rules and approval windows apply to every connection.',
  'conn.scope': 'Scope',
  'conn.noLease': 'No lease · until revoked',
  'conn.readToolsOnly': 'Read tools only',
  'conn.allTools': 'All tools',
  'conn.readOnly': 'Read only',
  'conn.followRules': 'Follow tool rules',
  'conn.activeTag': 'Active',
  'conn.revokeConfirm': 'Revoke this token and cancel its approvals?',
  'conn.newTitle': 'New connection',
  'conn.newHelp':
    'Create a token for one AI client. You will copy the address and token into its MCP settings. The token is shown only once.',
  'conn.agentName': 'Agent name',
  'conn.agentNameHelp': 'A name you will recognize later, such as the app or person using it.',
  'conn.access': 'Access',
  'conn.accessHelp':
    'Read only is safest for a first trial. It cannot write files or start jobs.',
  'conn.lifetime': 'Lifetime',
  'conn.lifetimeHelp':
    'A timed lease expires by itself. No lease lasts until you revoke it.',
  'conn.timedLease': 'Timed lease',
  'conn.noLeaseOption': 'No lease · until revoked',
  'conn.leaseIn': 'Lease in minutes',
  'conn.leaseHelp': '1 to 1440 minutes.',
  'conn.limitTools': 'Limit this connection to selected tools',
  'conn.limitToolsHelp': 'Defaults and read-only restrictions still apply.',
  'conn.limitHelp':
    'Choose tools and individual jobs. Read-only restrictions and global tool rules still apply.',
  'conn.jobLabel': 'Job · {name}',
  'conn.tokenNotice':
    'The token is tied to this connection only. Revoking it cancels its pending approvals.',
  'conn.copyNow': 'Copy this token now',
  'conn.copyNowHelp':
    "Paste both values into your AI client's MCP or custom connector settings. The token cannot be shown again after you close this panel.",
  'conn.mcpAddress': 'MCP address',
  'conn.connectionToken': 'Connection token',
  'conn.copyAddress': 'Copy address',
  'conn.copyToken': 'Copy token',
  'conn.tokenHelp':
    'Add the token as a Bearer token in the Authorization header. Keep it out of chat messages and screenshots.',
  'conn.testHelp':
    'Checks that the token is valid and whether a read tool is allowed. It does not open your AI client or create an approval request.',
  'conn.testReadyAllow': 'Token is valid. {tool} is allowed for this connection.',
  'conn.testReadyAsk':
    'Token is valid. {tool} will ask for approval when your client calls it.',
  'conn.testNoTool':
    "Token is valid, but no read tool is allowed by this connection's scope and rules.",
  'appr.queue': 'Approval queue',
  'appr.live': 'Live, refreshes every 4 s',
  'appr.pendingTag': 'Pending',
  'appr.rejectedTag': 'Rejected',
  'appr.approvedTag': 'Approved',
  'appr.empty': 'Nothing to review',
  'appr.emptySub': 'Requests that need your approval will appear here.',
  'appr.pendingNotice': '{count} pending.',
  'appr.noticeRest':
    'The first decision wins across this console, the CLI, and enabled channels. Unanswered requests expire.',
  'appr.rejectedNote': 'Rejected · The agent can read the decision in activity.',
  'appr.approvedNote': 'Approved · Waiting for the agent to resume',
  'pol.defaults': 'Connection defaults',
  'pol.defaultsHelp':
    'Applied when a new token is issued. Override them per connection in Add connection.',
  'pol.toolPermissions': 'Tool permissions',
  'pol.askOnWrites': 'Ask on writes and jobs',
  'pol.customRules': 'Custom rules',
  'pol.ruleAllow': 'Allow',
  'pol.ruleAsk': 'Ask',
  'pol.ruleDeny': 'Deny',
  'pol.allowRuns': 'runs without asking.',
  'pol.askWaits': 'waits for your decision.',
  'pol.denyBlocks': 'blocks the tool.',
  'pol.rulesRest':
    'Rules apply to all connections; read-only connections can never write or start jobs. Changes take effect after saving.',
  'pol.leaseHelp': '1 to 1440 minutes. Shorter leases contain a leaked token.',
  'pol.approvalIn': 'Approval in minutes',
  'pol.approvalHelp': '1 to 60 minutes. Token expiry can shorten the window.',
  'pol.saveNote':
    'Saving expires open approvals. Existing token lifetimes stay unchanged.',
  'pol.changedElsewhere': 'Policy changed elsewhere. Discard edits to reload.',
  'msg.copied': 'Copied to clipboard.',
  'msg.copyFailed': 'Copy the text manually. Clipboard access is disabled.',
  'msg.connectionCreated': 'Connection created.',
  'msg.tokenRevoked': 'Token revoked.',
  'msg.policySaved': 'Policy saved.',
  'msg.accessPaused': 'Access paused.',
  'msg.accessResumed': 'Access resumed.',
  'msg.requestRejected': 'Request rejected.',
  'msg.approvedResume': 'Approved. The agent can now resume.',
  'msg.pauseConfirm':
    'Block new tool calls and clear open approvals? Jobs already running can finish.',
  'msg.killConfirm':
    'Lock this gateway and revoke every agent token? This also cancels managed jobs, closes the desktop, clears approvals and disables schedules, channels and native connectors. Completed changes cannot be undone.',
  'msg.tunnelConnected': 'Tunnel connected.',
  'msg.tunnelReconnecting': 'Tunnel reconnecting.',
  'msg.tunnelDisconnected': 'Tunnel disconnected.',
  'msg.tunnelForgot': 'Tunnel configuration removed.',
  'msg.tunnelSaved': 'Tunnel hostname saved.',
  'msg.tunnelRemoved': 'URL removed. Stop the proxy separately.',
  'msg.channelTestSent': 'Test notification sent. Check the receiving device.',
  'msg.channelSaved': 'Saved to private service.env. Restart the gateway to apply.',
  'msg.channelCleared': 'Channel configuration cleared. Restart the gateway to apply.',
  'msg.recoveryUpdated': 'Recovery settings updated.',
  'msg.writeReverted': 'Write reverted.',
  'help.kicker': 'Guide',
  'help.title': 'Help and guide',
  'help.close': 'Close help',
  'help.closeGuide': 'Close guide',
  'help.intro':
    'A short tour for first-time owners. Nothing here changes your setup until you choose a button.',
  'help.startTitle': 'Start here',
  'help.addConnection': 'Add a connection',
  'help.step1Title': 'Create a connection.',
  'help.step1':
    'Give each AI client its own token. A read-only, timed connection is the safest first try.',
  'help.step2Title': 'Copy the address and token into your AI client.',
  'help.step2':
    'Look for custom MCP or Streamable HTTP settings in the client. Use the address below and send the token as a Bearer token in the Authorization header.',
  'help.copyAddress': 'Copy guide address',
  'help.addressCopied': 'Address copied to the clipboard.',
  'help.step3Title': 'Review requests when they arrive.',
  'help.step3':
    'Anything set to Ask waits under Approvals. Approve once or reject. A request expires if you do nothing, and the first decision wins.',
  'help.openApprovals': 'Open Approvals',
  'help.wordsTitle': 'Words you may see',
  'help.questionsTitle': 'Common questions',
  'help.q1Title': 'Where is my token?',
  'help.q1':
    'A connection token is shown once when you create it. If you lose it, revoke that connection and add a new one.',
  'help.q2Title': 'Do I need a model or a GPU?',
  'help.q2':
    'No. Keyword memory search works without a model. Open Models for optional embedding and chat choices with device requirements.',
  'help.q3Title': 'Can I approve from my phone?',
  'help.q3':
    'Yes, after you connect Telegram or another channel under Approvals, Channels. Channels start off and are optional.',
  'help.more':
    'More detail: the repository docs include docs/getting-started.md, docs/approvals.md, docs/models.md and docs/access.md.',
  'term.ownerKey': 'Owner key',
  'term.ownerKeyDesc': 'Unlocks this console on this computer. Never give it to an AI client.',
  'term.connection': 'Connection',
  'term.connectionDesc':
    'One AI client plus its own private token. You can revoke it without affecting others.',
  'term.agentToken': 'Agent token',
  'term.agentTokenDesc': 'The secret a client sends with every request. Create it under Connections.',
  'term.mcp': 'MCP',
  'term.mcpDesc':
    'The standard way AI clients talk to tools. AnywhereMCP gives each client one MCP address.',
  'term.local': 'Local only',
  'term.localDesc':
    'The gateway listens on this computer. Remote clients need an HTTPS tunnel or proxy you control.',
  'term.rules': 'Allow, Ask, Deny',
  'term.rulesDesc': 'Allow runs right away. Ask waits for your decision. Deny blocks the tool.',
  'term.lease': 'Lease',
  'term.leaseDesc': 'How long a token works before it expires. Short leases contain a leaked token.',
  'term.kill': 'Kill switch',
  'term.killDesc':
    'Stops everything at once: revokes all tokens, clears requests, stops jobs and disables channels.',
  'term.embeddings': 'Embeddings',
  'term.embeddingsDesc':
    'Optional model that helps memory search find related meaning, not just exact words.',
  'term.handoff': 'Handoff',
  'term.handoffDesc': 'A short summary one assistant leaves for the next session.',
  'help.guideAddrAria': 'Copy guide address',
} as const

export type MessageKey = keyof typeof en

const id: Record<MessageKey, string> = {
  'nav.overview': 'Ringkasan',
  'nav.connections': 'Koneksi',
  'nav.approvals': 'Persetujuan',
  'nav.policies': 'Kebijakan',
  'nav.memory': 'Memori',
  'nav.models': 'Model',
  'nav.chat': 'Chat',
  'nav.workflows': 'Alur kerja',
  'nav.activity': 'Aktivitas',
  'nav.settings': 'Pengaturan',
  'nav.help': 'Bantuan & panduan',
  'group.gateway': 'Gateway',
  'group.workspace': 'Ruang kerja',
  'group.automation': 'Otomasi',
  'status.offline': 'Offline',
  'status.emergencyLock': 'Kunci darurat',
  'status.paused': 'Akses dijeda',
  'status.running': 'Gateway berjalan · hanya lokal',
  'status.synced': 'Baru saja disinkronkan',
  'status.connecting': 'Menghubungkan',
  'action.refresh': 'Muat ulang',
  'action.toggleTheme': 'Ganti tema',
  'action.signOut': 'Keluar',
  'action.killSwitch': 'Hentikan paksa',
  'action.dismiss': 'Tutup',
  'action.resume': 'Lanjutkan',
  'action.pauseAccess': 'Jeda akses',
  'action.addConnection': 'Tambah koneksi',
  'action.reject': 'Tolak',
  'action.revoke': 'Cabut',
  'action.approveOnce': 'Setujui sekali',
  'action.reviewRequest': 'Tinjau permintaan',
  'action.savePolicy': 'Simpan kebijakan',
  'action.discardEdits': 'Buang perubahan',
  'action.cancel': 'Batal',
  'action.done': 'Selesai',
  'action.createToken': 'Buat token',
  'action.testConnection': 'Uji koneksi',
  'action.testingConnection': 'Menguji koneksi...',
  'page.overview': 'Ringkasan',
  'page.connections': 'Koneksi',
  'page.approvals': 'Persetujuan',
  'page.policies': 'Kebijakan',
  'page.memory': 'Memori',
  'page.models': 'Model',
  'page.chat': 'Chat',
  'page.workflows': 'Alur kerja',
  'page.activity': 'Aktivitas',
  'page.settings': 'Pengaturan',
  'page.connectionsDesc':
    'Setiap koneksi adalah satu klien AI dengan token sendiri. Tambah koneksi, salin alamat dan tokennya ke klien, lalu cabut setelah selesai.',
  'page.approvalsDesc':
    'Permintaan yang menunggu keputusan Anda. Periksa buktinya, lalu setujui sekali atau tolak.',
  'page.policiesDesc':
    'Default untuk koneksi baru, izin tool, dan akses bersamaan. Masa berlaku token yang ada tidak berubah.',
  'page.settingsDesc':
    'Aplikasi desktop, tampilan, konektor dan desktop virtual. Gateway tetap diatur lewat CLI dan host ini.',
  'page.memoryDesc':
    'Catatan dan handoff yang dibagikan antar sesi dan agen. Jangan simpan rahasia; agen hanya melihat entri jika token dan aturan tool mengizinkan.',
  'page.modelsDesc':
    'Pilih model untuk chat dan memori semantik, atau buka panduan model untuk membandingkan kebutuhan perangkat. Kredensial dan server model tetap di host ini.',
  'page.chatDesc':
    'Tanya model lokal tentang ruang kerja ini. Saran tool dijalankan lewat token agen dan kebijakannya.',
  'page.workflowsDesc':
    'Jalankan job terdaftar secara berurutan. Setiap langkah butuh Allow. Langkah gagal menghentikan run dan jadwalnya.',
  'page.activityDesc':
    'Hingga 100 proses tool dan event terbaru. Ekspor tidak berisi argumen atau hasil.',
  'overview.noRequests': 'Tidak ada permintaan yang menunggu keputusan.',
  'overview.requestNeeds': '{count} permintaan menunggu keputusan Anda.',
  'overview.requestsNeed': '{count} permintaan menunggu keputusan Anda.',
  'overview.connectionActive': '{count} koneksi aktif.',
  'overview.connectionsActive': '{count} koneksi aktif.',
  'locked.title': 'Gateway terkunci',
  'locked.body':
    'Token agen sudah dicabut. Permintaan terbuka kedaluwarsa. Tinjau aktivitas sebelum membuka kunci. Akses tetap dijeda sampai Anda melanjutkannya.',
  'locked.confirm': 'Hapus kunci darurat? Token dan jadwal tetap nonaktif.',
  'locked.unlocked': 'Kunci dibuka. Akses tetap dijeda.',
  'locked.unlock': 'Buka kunci gateway',
  'notice.paused': 'Panggilan tool baru dijeda. Lanjutkan akses dari Ringkasan.',
  'tabs.approvalView': 'Tampilan persetujuan',
  'tabs.queue': 'Antrean · {count}',
  'tabs.channels': 'Kanal',
  'tabs.policiesView': 'Tampilan kebijakan',
  'tabs.rules': 'Aturan',
  'tabs.concurrency': 'Konkurensi',
  'start.title': 'Mulai di sini',
  'start.intro':
    'Tiga langkah untuk menghubungkan asisten AI pertama. Setiap perubahan tetap menunggu persetujuan Anda saat aturannya Ask.',
  'start.step1Title': 'Buat koneksi.',
  'start.step1':
    'Beri klien AI ini token sendiri. Hanya baca dan masa berlaku terbatas adalah pengaturan awal paling aman.',
  'start.step2Title': 'Tempel alamat dan token ke klien AI Anda.',
  'start.step2':
    'Alamatnya ada di bawah. Tempel token ke pengaturan MCP klien sebagai Bearer token, jangan ke pesan chat.',
  'start.step3Title': 'Tinjau permintaan saat masuk.',
  'start.step3':
    'Apa pun yang disetel Ask menunggu di Persetujuan. Setujui sekali atau tolak; permintaan kedaluwarsa jika dibiarkan.',
  'start.addFirst': 'Tambah koneksi pertama',
  'start.openGuide': 'Buka panduan',
  'ov.decisionQueue': 'Antrean keputusan',
  'ov.pending': '{count} menunggu',
  'ov.allApprovals': 'Semua persetujuan',
  'ov.recentlyResolved': 'Baru diselesaikan',
  'ov.activity': 'Aktivitas',
  'ov.allActivity': 'Semua aktivitas',
  'ov.noRuns': 'Belum ada catatan proses',
  'ov.noRunsSub': 'Panggilan tool muncul di sini setelah selesai.',
  'ov.inProgress': 'Sedang berjalan',
  'ov.addressTitle': 'Alamat untuk klien AI',
  'ov.tagLocal': 'Lokal',
  'ov.addressHelp':
    'Tempel alamat MCP ini ke klien AI Anda dan kirim token koneksi itu sebagai Bearer token. Alamat ini tetap di komputer ini kecuali Anda menghubungkan tunnel. Kunci pemilik hanya untuk konsol ini.',
  'ov.gateway': 'Gateway',
  'ov.status': 'Status',
  'ov.running': 'Berjalan',
  'ov.workspace': 'Ruang kerja',
  'ov.ownerApi': 'Owner API',
  'ov.mcpListener': 'Listener MCP',
  'ov.version': 'Versi',
  'ov.posture': 'Kondisi akses',
  'ov.connections': 'Koneksi',
  'ov.activeCount': '{count} aktif',
  'ov.inFlight': 'Panggilan berjalan',
  'ov.of': '{a} dari {b}',
  'ov.newTokens': 'Token baru',
  'ov.readOnly': 'Hanya baca',
  'ov.followRules': 'Ikuti aturan tool',
  'ov.approvalWindow': 'Batas persetujuan',
  'ov.minutes': '{count} menit',
  'ov.minutesLeft': 'sisa {count} menit',
  'ov.expires': 'Kedaluwarsa {time}',
  'ov.killNote':
    'Hentikan paksa mencabut semua token, menghapus permintaan menunggu dan menghentikan job yang berjalan.',
  'ov.emptyApprovals': 'Tidak ada yang perlu ditinjau',
  'ov.emptyApprovalsSub': 'Permintaan yang butuh persetujuan Anda akan muncul di sini.',
  'settings.desktopApp': 'Aplikasi desktop',
  'settings.appearance': 'Tampilan',
  'settings.theme': 'Tema',
  'settings.themeLight': 'Terang',
  'settings.themeDark': 'Gelap',
  'settings.themeSystem': 'Sistem',
  'settings.themeHelp': 'Ikuti pengaturan host secara default.',
  'settings.language': 'Bahasa',
  'settings.languageHelp': 'Pilih bahasa konsol. Perubahan langsung diterapkan.',
  'conn.gatewayEndpoint': 'Endpoint gateway',
  'conn.copyEndpoint': 'Salin endpoint',
  'conn.helper':
    'Hanya loopback. Klien jarak jauh memakai tunnel HTTPS yang Anda kelola; hanya listener MCP yang diteruskan, owner API tidak pernah.',
  'conn.active': 'Koneksi aktif',
  'conn.tokens': '{count} token',
  'conn.noActive': 'Tidak ada token aktif. Tambah koneksi untuk memberi akses agen.',
  'conn.pageNote':
    'Token hanya baca tidak bisa menulis atau memulai job. Aturan tool dan batas persetujuan berlaku untuk semua koneksi.',
  'conn.scope': 'Cakupan',
  'conn.noLease': 'Tanpa masa berlaku · sampai dicabut',
  'conn.readToolsOnly': 'Hanya tool baca',
  'conn.allTools': 'Semua tool',
  'conn.readOnly': 'Hanya baca',
  'conn.followRules': 'Ikuti aturan tool',
  'conn.activeTag': 'Aktif',
  'conn.revokeConfirm': 'Cabut token ini dan batalkan persetujuannya?',
  'conn.newTitle': 'Koneksi baru',
  'conn.newHelp':
    'Buat token untuk satu klien AI. Anda akan menyalin alamat dan token ke pengaturan MCP klien. Token hanya ditampilkan sekali.',
  'conn.agentName': 'Nama agen',
  'conn.agentNameHelp': 'Nama yang mudah dikenali nanti, misalnya aplikasi atau orang yang memakainya.',
  'conn.access': 'Akses',
  'conn.accessHelp':
    'Hanya baca paling aman untuk percobaan pertama. Tidak bisa menulis file atau memulai job.',
  'conn.lifetime': 'Masa berlaku',
  'conn.lifetimeHelp':
    'Masa berlaku terbatas berakhir sendiri. Tanpa masa berlaku bertahan sampai Anda mencabutnya.',
  'conn.timedLease': 'Masa berlaku terbatas',
  'conn.noLeaseOption': 'Tanpa masa berlaku · sampai dicabut',
  'conn.leaseIn': 'Masa berlaku (menit)',
  'conn.leaseHelp': '1 sampai 1440 menit.',
  'conn.limitTools': 'Batasi koneksi ini ke tool tertentu',
  'conn.limitToolsHelp': 'Default dan batasan hanya baca tetap berlaku.',
  'conn.limitHelp':
    'Pilih tool dan job tertentu. Batasan hanya baca dan aturan tool global tetap berlaku.',
  'conn.jobLabel': 'Job · {name}',
  'conn.tokenNotice':
    'Token ini hanya untuk koneksi ini. Mencabutnya membatalkan persetujuan yang masih menunggu.',
  'conn.copyNow': 'Salin token ini sekarang',
  'conn.copyNowHelp':
    'Tempel kedua nilai ke pengaturan MCP atau konektor kustom klien AI Anda. Token tidak bisa ditampilkan lagi setelah panel ini ditutup.',
  'conn.mcpAddress': 'Alamat MCP',
  'conn.connectionToken': 'Token koneksi',
  'conn.copyAddress': 'Salin alamat',
  'conn.copyToken': 'Salin token',
  'conn.tokenHelp':
    'Tambahkan token sebagai Bearer token di header Authorization. Jangan taruh di pesan chat atau screenshot.',
  'conn.testHelp':
    'Memeriksa apakah token valid dan apakah tool baca diizinkan. Tombol ini tidak membuka klien AI atau membuat permintaan persetujuan.',
  'conn.testReadyAllow': 'Token valid. {tool} diizinkan untuk koneksi ini.',
  'conn.testReadyAsk':
    'Token valid. {tool} akan meminta persetujuan saat klien Anda memanggilnya.',
  'conn.testNoTool':
    'Token valid, tetapi tidak ada tool baca yang diizinkan oleh cakupan dan aturan koneksi ini.',
  'appr.queue': 'Antrean persetujuan',
  'appr.live': 'Langsung, diperbarui tiap 4 detik',
  'appr.pendingTag': 'Menunggu',
  'appr.rejectedTag': 'Ditolak',
  'appr.approvedTag': 'Disetujui',
  'appr.empty': 'Tidak ada yang perlu ditinjau',
  'appr.emptySub': 'Permintaan yang butuh persetujuan Anda akan muncul di sini.',
  'appr.pendingNotice': '{count} menunggu.',
  'appr.noticeRest':
    'Keputusan pertama menang di konsol ini, CLI, dan kanal yang aktif. Permintaan tanpa jawaban kedaluwarsa.',
  'appr.rejectedNote': 'Ditolak · Agen bisa membaca keputusannya di aktivitas.',
  'appr.approvedNote': 'Disetujui · Menunggu agen melanjutkan',
  'pol.defaults': 'Default koneksi',
  'pol.defaultsHelp':
    'Diterapkan saat token baru dibuat. Ubah per koneksi di Tambah koneksi.',
  'pol.toolPermissions': 'Izin tool',
  'pol.askOnWrites': 'Tanya untuk tulis dan job',
  'pol.customRules': 'Aturan kustom',
  'pol.ruleAllow': 'Izinkan',
  'pol.ruleAsk': 'Tanya',
  'pol.ruleDeny': 'Tolak',
  'pol.allowRuns': 'langsung berjalan tanpa bertanya.',
  'pol.askWaits': 'menunggu keputusan Anda.',
  'pol.denyBlocks': 'memblokir tool.',
  'pol.rulesRest':
    'Aturan berlaku untuk semua koneksi; koneksi hanya baca tidak bisa menulis atau memulai job. Perubahan berlaku setelah disimpan.',
  'pol.leaseHelp': '1 sampai 1440 menit. Masa berlaku pendek membatasi token yang bocor.',
  'pol.approvalIn': 'Persetujuan dalam menit',
  'pol.approvalHelp': '1 sampai 60 menit. Token yang kedaluwarsa bisa mempersingkat batasnya.',
  'pol.saveNote':
    'Menyimpan mengedaluwarsakan persetujuan terbuka. Masa berlaku token yang ada tidak berubah.',
  'pol.changedElsewhere': 'Kebijakan berubah di tempat lain. Buang perubahan untuk memuat ulang.',
  'msg.copied': 'Disalin ke clipboard.',
  'msg.copyFailed': 'Salin teks secara manual. Akses clipboard dimatikan.',
  'msg.connectionCreated': 'Koneksi dibuat.',
  'msg.tokenRevoked': 'Token dicabut.',
  'msg.policySaved': 'Kebijakan disimpan.',
  'msg.accessPaused': 'Akses dijeda.',
  'msg.accessResumed': 'Akses dilanjutkan.',
  'msg.requestRejected': 'Permintaan ditolak.',
  'msg.approvedResume': 'Disetujui. Agen bisa melanjutkan sekarang.',
  'msg.pauseConfirm':
    'Blokir panggilan tool baru dan hapus persetujuan terbuka? Job yang sudah berjalan boleh selesai.',
  'msg.killConfirm':
    'Kunci gateway ini dan cabut semua token agen? Ini juga membatalkan job terkelola, menutup desktop, menghapus persetujuan serta menonaktifkan jadwal, kanal dan konektor native. Perubahan yang selesai tidak bisa dibatalkan.',
  'msg.tunnelConnected': 'Tunnel terhubung.',
  'msg.tunnelReconnecting': 'Tunnel menyambung ulang.',
  'msg.tunnelDisconnected': 'Tunnel diputus.',
  'msg.tunnelForgot': 'Konfigurasi tunnel dihapus.',
  'msg.tunnelSaved': 'Hostname tunnel disimpan.',
  'msg.tunnelRemoved': 'URL dihapus. Hentikan proxy secara terpisah.',
  'msg.channelTestSent': 'Notifikasi uji terkirim. Cek perangkat penerima.',
  'msg.channelSaved': 'Disimpan ke service.env privat. Restart gateway untuk menerapkan.',
  'msg.channelCleared': 'Konfigurasi kanal dihapus. Restart gateway untuk menerapkan.',
  'msg.recoveryUpdated': 'Pengaturan pemulihan diperbarui.',
  'msg.writeReverted': 'Penulisan dibatalkan.',
  'help.kicker': 'Panduan',
  'help.title': 'Bantuan dan panduan',
  'help.close': 'Tutup bantuan',
  'help.closeGuide': 'Tutup panduan',
  'help.intro':
    'Tur singkat untuk pemilik baru. Tidak ada yang mengubah pengaturan Anda sampai Anda memilih tombol.',
  'help.startTitle': 'Mulai di sini',
  'help.addConnection': 'Tambah koneksi',
  'help.step1Title': 'Buat koneksi.',
  'help.step1':
    'Beri setiap klien AI token sendiri. Koneksi hanya baca dengan masa berlaku terbatas adalah percobaan pertama paling aman.',
  'help.step2Title': 'Salin alamat dan token ke klien AI Anda.',
  'help.step2':
    'Cari pengaturan MCP kustom atau Streamable HTTP di klien. Pakai alamat di bawah dan kirim token sebagai Bearer token di header Authorization.',
  'help.copyAddress': 'Salin alamat panduan',
  'help.addressCopied': 'Alamat disalin ke clipboard.',
  'help.step3Title': 'Tinjau permintaan saat masuk.',
  'help.step3':
    'Apa pun yang disetel Ask menunggu di Persetujuan. Setujui sekali atau tolak. Permintaan kedaluwarsa jika dibiarkan, dan keputusan pertama menang.',
  'help.openApprovals': 'Buka Persetujuan',
  'help.wordsTitle': 'Istilah yang mungkin Anda lihat',
  'help.questionsTitle': 'Pertanyaan umum',
  'help.q1Title': 'Di mana token saya?',
  'help.q1':
    'Token koneksi ditampilkan sekali saat Anda membuatnya. Jika hilang, cabut koneksi itu dan tambah koneksi baru.',
  'help.q2Title': 'Apakah perlu model atau GPU?',
  'help.q2':
    'Tidak. Pencarian memori kata kunci berjalan tanpa model. Buka Model untuk pilihan embedding dan chat opsional beserta kebutuhan perangkat.',
  'help.q3Title': 'Bisakah menyetujui dari HP?',
  'help.q3':
    'Bisa, setelah Anda menghubungkan Telegram atau kanal lain di Persetujuan, Kanal. Kanal mulai nonaktif dan bersifat opsional.',
  'help.more':
    'Detail lainnya: dokumen repositori mencakup docs/getting-started.md, docs/approvals.md, docs/models.md dan docs/access.md.',
  'term.ownerKey': 'Kunci pemilik',
  'term.ownerKeyDesc': 'Membuka konsol ini di komputer ini. Jangan pernah diberikan ke klien AI.',
  'term.connection': 'Koneksi',
  'term.connectionDesc':
    'Satu klien AI beserta token privatnya. Bisa dicabut tanpa memengaruhi yang lain.',
  'term.agentToken': 'Token agen',
  'term.agentTokenDesc': 'Rahasia yang dikirim klien di setiap permintaan. Buat di Koneksi.',
  'term.mcp': 'MCP',
  'term.mcpDesc':
    'Cara standar klien AI berbicara dengan tool. AnywhereMCP memberi setiap klien satu alamat MCP.',
  'term.local': 'Hanya lokal',
  'term.localDesc':
    'Gateway mendengarkan di komputer ini. Klien jarak jauh butuh tunnel HTTPS atau proxy yang Anda kendalikan.',
  'term.rules': 'Izinkan, Tanya, Tolak',
  'term.rulesDesc': 'Izinkan langsung berjalan. Tanya menunggu keputusan Anda. Tolak memblokir tool.',
  'term.lease': 'Masa berlaku',
  'term.leaseDesc': 'Berapa lama token bekerja sebelum kedaluwarsa. Masa berlaku pendek membatasi token bocor.',
  'term.kill': 'Hentikan paksa',
  'term.killDesc':
    'Menghentikan semuanya sekaligus: mencabut semua token, menghapus permintaan, menghentikan job dan menonaktifkan kanal.',
  'term.embeddings': 'Embeddings',
  'term.embeddingsDesc':
    'Model opsional yang membantu pencarian memori menemukan makna terkait, bukan hanya kata persis.',
  'term.handoff': 'Handoff',
  'term.handoffDesc': 'Ringkasan singkat yang ditinggalkan satu asisten untuk sesi berikutnya.',
  'help.guideAddrAria': 'Salin alamat panduan',
}

export function t(
  lang: Locale,
  key: MessageKey,
  vars?: Record<string, string | number>,
): string {
  let text = (lang === 'id' ? id[key] : en[key]) ?? en[key] ?? key
  if (vars) {
    for (const [name, value] of Object.entries(vars)) {
      text = text.replaceAll(`{${name}}`, String(value))
    }
  }
  return text
}
