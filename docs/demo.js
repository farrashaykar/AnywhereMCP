const byId = (id) => document.getElementById(id)
function render(state, text) {
  byId('approve').disabled = byId('deny').disabled = state !== 'pending'
  byId('resume').disabled = state !== 'approved'
  byId('reply').textContent = text
}
const initial = byId('reply').textContent
byId('approve').onclick = () => render('approved', 'Approved. The reviewer still needs to resume this exact request.')
byId('deny').onclick = () => render('rejected', 'Rejected. The file stays private.')
byId('resume').onclick = () => render('consumed', 'README.md returned “Hello from the workspace”. This approval is now spent.')
byId('reset').onclick = () => render('pending', initial)
