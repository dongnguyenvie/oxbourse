import * as SwitchPrimitives from '@rn-primitives/switch';
import { cn } from '@/shared/utils/cn';

function Switch({
  className,
  ...props
}: SwitchPrimitives.RootProps & React.RefAttributes<SwitchPrimitives.RootRef>) {
  return (
    <SwitchPrimitives.Root
      className={cn(
        'h-8 w-14 shrink-0 flex-row items-center rounded-full border-2 border-transparent',
        props.checked ? 'bg-primary' : 'bg-input',
        props.disabled && 'opacity-50',
        className,
      )}
      {...props}
    >
      <SwitchPrimitives.Thumb
        className={cn('size-6 rounded-full bg-white shadow-md', props.checked ? 'ml-auto' : 'ml-0')}
      />
    </SwitchPrimitives.Root>
  );
}

export { Switch };
