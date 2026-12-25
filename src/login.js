// The password manager's one script in a page's sign-in form. Given a login it fills it in;
// given only a site it reads what the person has typed. Either only on that site, over https.
(login) => {
  // Asked first, before anything of the page's own runs: the page may have moved on since the
  // browser looked at its address. A page can change neither `location` nor what === does.
  const at = location.hostname;
  if (location.protocol !== 'https:' || (at !== login.host && at !== 'www.' + login.host)) return 'elsewhere';
  const shown = (e) => !e.disabled && !e.readOnly && e.getClientRects().length > 0;
  const passwords = [...document.querySelectorAll('input[type=password]')].filter(shown);
  const secret = passwords.find((e) => e.value) || passwords[0];
  const fields = [...(secret?.form || document).querySelectorAll('input:not([type]),input[type=text],input[type=email],input[type=tel]')].filter(shown);
  // The name is asked for before the password; a form that asks for it first says so itself.
  const name = secret
    ? fields.filter((e) => e.compareDocumentPosition(secret) & Node.DOCUMENT_POSITION_FOLLOWING).pop()
    : fields.find((e) => e.type === 'email' || /user|mail|login|account|phone/i.test(`${e.autocomplete} ${e.name} ${e.id}`));
  if (login.password === undefined) return secret && secret.value ? { user: name ? name.value : '', password: secret.value } : null;
  const set = (field, value) => {
    // As if typed, so that the page's own scripts notice it.
    Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value').set.call(field, value);
    field.dispatchEvent(new Event('input', { bubbles: true }));
    field.dispatchEvent(new Event('change', { bubbles: true }));
  };
  if (name && login.user) set(name, login.user);
  if (secret) set(secret, login.password);
  return secret ? 'filled' : name && login.user ? 'name' : 'nothing';
}
