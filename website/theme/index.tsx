import { Layout as BaseLayout } from '@rspress/core/theme-original';
import { Demos } from './Demos';
import './demos.css';

export * from '@rspress/core/theme-original';

// The home page shows the demos under the feature cards.
export function Layout() {
  return <BaseLayout afterFeatures={<Demos />} />;
}
