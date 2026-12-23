// Release signing. UPDATE_SIGNING_KEY is an Ed25519 private key in PEM form.
//   node installer/update-key.mjs public                 prints the public key for the build
//   node installer/update-key.mjs sign <setup> <version> writes <setup>.sig
import { createHash, createPrivateKey, createPublicKey, sign } from 'node:crypto'
import { readFileSync, writeFileSync } from 'node:fs'

const [command, setup, version] = process.argv.slice(2)
if (!process.env.UPDATE_SIGNING_KEY) throw new Error('UPDATE_SIGNING_KEY is not set')
const key = createPrivateKey(process.env.UPDATE_SIGNING_KEY)
if (key.asymmetricKeyType !== 'ed25519') throw new Error('UPDATE_SIGNING_KEY must be Ed25519')

if (command === 'public') {
  const { x } = createPublicKey(key).export({ format: 'jwk' })
  console.log(Buffer.from(x, 'base64url').toString('base64'))
} else if (command === 'sign' && setup && version) {
  // Must match src/updater.rs.
  const digest = createHash('sha256').update(readFileSync(setup)).digest('base64')
  const signature = sign(null, Buffer.from(`harbor-vault ${version}\n${digest}`), key)
  writeFileSync(`${setup}.sig`, signature.toString('base64'))
} else {
  throw new Error('Use: public | sign <setup> <version>')
}
