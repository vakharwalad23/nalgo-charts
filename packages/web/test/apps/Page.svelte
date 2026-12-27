<script>
  import { chart } from '../../dist/svelte.js'

  let options = $state.raw(null)
  window.app = {
    show: (props) => (options = props),
    hide: () => (options = null),
  }
</script>

{#if options}
  <div use:chart={options}></div>
{/if}
