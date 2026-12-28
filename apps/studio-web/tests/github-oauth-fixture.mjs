// Loaded only into the disposable Vite test process.
const original = globalThis.fetch;
globalThis.fetch = async (target, init) => {
  if (target === "https://github.com/login/oauth/access_token") {
    if (init.body.get("code") !== "fixture" || !init.body.get("code_verifier"))
      return new Response(null, { status: 400 });
    return Response.json({
      access_token: "fixture-credential",
      expires_in: 300,
    });
  }
  if (
    target === "https://api.github.com/user" &&
    init.headers.Authorization === "Bearer fixture-credential"
  )
    return Response.json({ id: 17 });
  if (String(target).startsWith("https://"))
    throw Error("Unexpected outbound test request");
  return original(target, init);
};
