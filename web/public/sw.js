// Never cache approval cards, owner responses or an outdated console.
self.addEventListener('fetch', (event) => {
  if (event.request.mode !== 'navigate') return
  event.respondWith(
    fetch(event.request).catch(() => new Response(
      'The local gateway is offline. Reconnect and reload to review requests.',
      {status: 503, headers: {'Content-Type':'text/plain','Cache-Control':'no-store'}},
    )),
  )
})
