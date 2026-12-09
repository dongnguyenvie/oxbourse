import * as TabsPrimitive from '@rn-primitives/tabs';
import { TextClassContext } from '@/shared/ui/text';
import { cn } from '@/shared/utils/cn';

function Tabs({ className, ...props }: TabsPrimitive.RootProps & React.RefAttributes<TabsPrimitive.RootRef>) {
  return <TabsPrimitive.Root className={cn('flex flex-col gap-2', className)} {...props} />;
}

function TabsList({
  className,
  ...props
}: TabsPrimitive.ListProps & React.RefAttributes<TabsPrimitive.ListRef>) {
  return (
    <TabsPrimitive.List
      className={cn('h-11 flex-row items-center justify-center rounded-full bg-muted p-1', className)}
      {...props}
    />
  );
}

function TabsTrigger({
  className,
  ...props
}: TabsPrimitive.TriggerProps & React.RefAttributes<TabsPrimitive.TriggerRef>) {
  const { value } = TabsPrimitive.useRootContext();
  const active = value === props.value;
  return (
    <TextClassContext.Provider
      value={cn('text-sm font-semibold', active ? 'text-primary' : 'text-muted-foreground')}
    >
      {/* `shadow-sm` sets CSS variables, so every trigger carries it from the first render: adding it
          later makes css-interop remount the component and its dev warning crashes under expo-router. */}
      <TabsPrimitive.Trigger
        className={cn(
          'h-full flex-1 flex-row items-center justify-center rounded-full px-4 shadow-sm',
          active ? 'bg-background shadow-black/10' : 'shadow-transparent',
          props.disabled && 'opacity-50',
          className,
        )}
        {...props}
      />
    </TextClassContext.Provider>
  );
}

function TabsContent({
  className,
  ...props
}: TabsPrimitive.ContentProps & React.RefAttributes<TabsPrimitive.ContentRef>) {
  return <TabsPrimitive.Content className={cn(className)} {...props} />;
}

export { Tabs, TabsContent, TabsList, TabsTrigger };
